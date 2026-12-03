//! The agent loop. Stateless between steps: everything lives in the
//! conversation (messages + one pending action), so a reload or a crash
//! never loses a decision the user still has to make.
//!
//! One user turn: call the model, run read tools straight away, stop at the
//! first write tool and persist it as `pending` together with the calls still
//! queued and the results collected so far. `resolve` runs or refuses it and
//! carries on. Every tool call gets exactly one result, in order.

use std::collections::{HashMap, VecDeque};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use super::http::{Body, HttpError, HttpRequest, Transport};
use super::prompt;
use super::providers::{self, sse::Parser, ProviderKind, Stop, StreamEvent, ToolCall, Turn};
use super::store::{self, Conversation, StoredMessage};
use super::tools::{self, PendingAction, Scope};
use crate::database::Db;
use crate::error::{AppError, AppResult};
use crate::projects;

/// Model calls allowed for one user message (or one approval).
pub const MAX_CALLS: usize = 12;

pub struct Provider {
    pub kind: ProviderKind,
    pub label: &'static str,
    pub base: String,
    pub key: Option<String>,
    pub model: String,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum AgentEvent {
    Text { delta: String },
    Tool { name: String, label: String },
    Pending { action: PendingAction },
    Done,
    Error { message: String },
}

/// What `conversation.pending` holds.
#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Pending {
    pub action: PendingAction,
    pub queue: Vec<ToolCall>,
    pub results: Vec<(String, String, bool)>,
}

pub struct Agent<'a, T: Transport> {
    pub db: &'a Db,
    pub http: &'a T,
    pub provider: Provider,
    pub cancel: &'a AtomicBool,
    pub emit: &'a (dyn Fn(AgentEvent) + Send + Sync),
    /// Starts commands the user approved; None where commands cannot run.
    pub launch: Option<&'a tools::Launcher<'a>>,
}

enum End {
    Done,
    Paused,
}

pub enum Streamed {
    Turn(Turn),
    /// The user pressed Stop; the text shown so far.
    Cancelled(String),
}

impl<T: Transport> Agent<'_, T> {
    pub async fn send(&self, conversation_id: &str, text: &str) -> AppResult<()> {
        let conv = self.db.with(|c| store::get(c, conversation_id))?;
        if conv.pending.is_some() {
            return Err(AppError::invalid(
                "Une action attend votre réponse : acceptez-la ou refusez-la d'abord",
            ));
        }
        let text = text.trim();
        if text.is_empty() {
            return Err(AppError::invalid("Le message est vide"));
        }
        let user = providers::wire(self.provider.kind).user(text);
        self.db.with(|c| {
            store::append(c, &conv.id, "user", &user)?;
            if conv.title == store::DEFAULT_TITLE {
                let title: String = text
                    .lines()
                    .next()
                    .unwrap_or(text)
                    .chars()
                    .take(60)
                    .collect();
                store::rename(c, &conv.id, &title)?;
            }
            Ok(())
        })?;
        self.finish(self.run(&conv).await);
        Ok(())
    }

    pub async fn resolve(&self, conversation_id: &str, approve: bool) -> AppResult<()> {
        let conv = self.db.with(|c| store::get(c, conversation_id))?;
        let pending: Pending = conv
            .pending
            .clone()
            .and_then(|v| serde_json::from_value(v).ok())
            .ok_or_else(|| AppError::invalid("Aucune action en attente"))?;
        let scope = Scope {
            project_id: conv.project_id.clone(),
        };
        let action = pending.action;
        let (content, is_error) = if approve {
            let result = if action.name == "run_command" {
                match (self.launch, action.project_id.as_deref()) {
                    (Some(launch), Some(pid)) => launch(
                        pid,
                        action
                            .args
                            .get("command")
                            .and_then(Value::as_str)
                            .unwrap_or(""),
                        action.args.get("cwd").and_then(Value::as_str).unwrap_or(""),
                    ),
                    _ => Err("Impossible de lancer une commande ici".into()),
                }
            } else {
                tools::run_write(self.db, &scope, &action)
            };
            match result {
                Ok(s) => (s, false),
                Err(e) => (e, true),
            }
        } else {
            (format!("L'utilisateur a refusé : {}", action.title), true)
        };
        (self.emit)(AgentEvent::Tool {
            name: action.name.clone(),
            label: content.clone(),
        });
        let mut results = pending.results;
        results.push((action.tool_call_id.clone(), content, is_error));
        self.db.with(|c| store::set_pending(c, &conv.id, None))?;
        let end = match self.process(&conv, &scope, pending.queue.into(), results, true) {
            Ok(End::Paused) => Ok(End::Paused),
            Ok(End::Done) => self.run(&conv).await,
            Err(e) => Err(e.to_string()),
        };
        self.finish(end);
        Ok(())
    }

    fn finish(&self, end: Result<End, String>) {
        match end {
            Ok(End::Done) => (self.emit)(AgentEvent::Done),
            Ok(End::Paused) => {}
            Err(message) => (self.emit)(AgentEvent::Error { message }),
        }
    }

    async fn run(&self, conv: &Conversation) -> Result<End, String> {
        let scope = Scope {
            project_id: conv.project_id.clone(),
        };
        let project = conv
            .project_id
            .as_deref()
            .and_then(|id| self.db.with(|c| projects::get(c, id)).ok());
        let today = crate::database::now();
        let system = prompt::system(project.as_ref(), &today[..10]);
        let defs = tools::definitions(&scope);
        for _ in 0..MAX_CALLS {
            if self.cancel.load(Ordering::Relaxed) {
                return Ok(End::Done);
            }
            let history: Vec<Value> = self
                .db
                .with(|c| store::messages(c, &conv.id))
                .map_err(|e| e.to_string())?
                .into_iter()
                .map(|m| m.raw)
                .collect();
            let wire = providers::wire(self.provider.kind);
            let body = wire.request(&self.provider.model, &system, &defs, &history);
            let on_text = |t: &str| {
                (self.emit)(AgentEvent::Text {
                    delta: t.to_string(),
                })
            };
            let turn = match stream(self.http, &self.provider, body, self.cancel, &on_text).await? {
                Streamed::Turn(t) => t,
                Streamed::Cancelled(text) => {
                    if !text.is_empty() {
                        let msg = text_message(self.provider.kind, &text);
                        self.store(&conv.id, &msg)?;
                    }
                    return Ok(End::Done);
                }
            };
            if !is_empty_assistant(&turn.assistant) {
                self.store(&conv.id, &turn.assistant)?;
            }
            if turn.calls.is_empty() {
                return match turn.stop {
                    Stop::MaxTokens => {
                        Err("La réponse a été coupée : elle dépassait la longueur maximale.".into())
                    }
                    Stop::Refusal => Err(format!(
                        "{} a refusé de répondre à cette demande.",
                        self.provider.label
                    )),
                    _ => Ok(End::Done),
                };
            }
            let runnable = !matches!(turn.stop, Stop::MaxTokens | Stop::Refusal);
            match self
                .process(conv, &scope, turn.calls.into(), vec![], runnable)
                .map_err(|e| e.to_string())?
            {
                End::Paused => return Ok(End::Paused),
                End::Done => {}
            }
        }
        Err(format!(
            "Arrêt après {MAX_CALLS} étapes sans réponse finale. Reformulez ou découpez la demande."
        ))
    }

    fn store(&self, conversation_id: &str, raw: &Value) -> Result<(), String> {
        let role = raw["role"].as_str().unwrap_or("assistant");
        self.db
            .with(|c| store::append(c, conversation_id, role, raw))
            .map(|_| ())
            .map_err(|e| e.to_string())
    }

    /// Runs reads, stops at the first write. Stores all results when none waits.
    fn process(
        &self,
        conv: &Conversation,
        scope: &Scope,
        mut calls: VecDeque<ToolCall>,
        mut results: Vec<(String, String, bool)>,
        runnable: bool,
    ) -> AppResult<End> {
        while let Some(call) = calls.pop_front() {
            if !runnable {
                results.push((
                    call.id,
                    "Réponse interrompue : cet outil n'a pas été exécuté.".into(),
                    true,
                ));
                continue;
            }
            if let Some(raw) = &call.invalid {
                results.push((call.id, json!({ "INVALID_JSON": raw }).to_string(), true));
                continue;
            }
            if tools::is_write(&call.name) {
                match tools::describe(self.db, scope, &call.name, &call.args) {
                    Ok(mut action) => {
                        action.tool_call_id = call.id.clone();
                        let pending = Pending {
                            action: action.clone(),
                            queue: calls.into(),
                            results,
                        };
                        let value = serde_json::to_value(&pending)
                            .map_err(|e| AppError::Internal(e.to_string()))?;
                        self.db
                            .with(|c| store::set_pending(c, &conv.id, Some(&value)))?;
                        (self.emit)(AgentEvent::Pending { action });
                        return Ok(End::Paused);
                    }
                    Err(e) => results.push((call.id, e, true)),
                }
                continue;
            }
            let label = tool_label(&call.name, &call.args);
            match tools::run_read(self.db, scope, &call.name, &call.args) {
                Ok(out) => {
                    (self.emit)(AgentEvent::Tool {
                        name: call.name.clone(),
                        label,
                    });
                    results.push((call.id, out, false));
                }
                Err(e) => {
                    (self.emit)(AgentEvent::Tool {
                        name: call.name.clone(),
                        label: format!("{label} (échec)"),
                    });
                    results.push((call.id, e, true));
                }
            }
        }
        if !results.is_empty() {
            let wire = providers::wire(self.provider.kind);
            self.db.with(|c| {
                for msg in wire.tool_results(&results) {
                    let role = msg["role"].as_str().unwrap_or("tool").to_string();
                    store::append(c, &conv.id, &role, &msg)?;
                }
                Ok(())
            })?;
        }
        Ok(End::Done)
    }
}

/// Sends one request and streams the answer, retrying once on 429/5xx.
pub async fn stream<T: Transport>(
    http: &T,
    p: &Provider,
    body: Value,
    cancel: &AtomicBool,
    on_text: &(dyn Fn(&str) + Send + Sync),
) -> Result<Streamed, String> {
    let request = || HttpRequest {
        url: providers::chat_url(p.kind, &p.base),
        headers: providers::headers(p.kind, p.key.as_deref()),
        body: body.clone(),
    };
    let mut res = match http.post(request()).await {
        Ok(b) => b,
        Err(e) => match retry_wait(&e) {
            Some(wait) => {
                tokio::time::sleep(wait).await;
                if cancel.load(Ordering::Relaxed) {
                    return Ok(Streamed::Cancelled(String::new()));
                }
                http.post(request())
                    .await
                    .map_err(|e| describe_error(p, e))?
            }
            None => return Err(describe_error(p, e)),
        },
    };
    let mut parser = Parser::default();
    let mut wire = providers::wire(p.kind);
    let mut text = String::new();
    let handle = |events: Vec<StreamEvent>, text: &mut String| -> Result<(), String> {
        for ev in events {
            match ev {
                StreamEvent::Text(t) => {
                    on_text(&t);
                    text.push_str(&t);
                }
                StreamEvent::Error(m) => return Err(format!("{} : {m}", p.label)),
            }
        }
        Ok(())
    };
    loop {
        if cancel.load(Ordering::Relaxed) {
            return Ok(Streamed::Cancelled(text));
        }
        match res.chunk().await {
            Ok(Some(bytes)) => {
                for ev in parser.feed(&bytes) {
                    let evs = wire.parse(&ev);
                    handle(evs, &mut text)?;
                }
            }
            Ok(None) => break,
            Err(e) => return Err(describe_error(p, e)),
        }
    }
    for ev in parser.finish() {
        let evs = wire.parse(&ev);
        handle(evs, &mut text)?;
    }
    Ok(Streamed::Turn(wire.finish()))
}

/// One request without tools; returns the whole text (drafts, "Tester").
pub async fn complete<T: Transport>(
    http: &T,
    p: &Provider,
    system: &str,
    user: &str,
) -> AppResult<String> {
    let wire = providers::wire(p.kind);
    let body = wire.request(&p.model, system, &[], &[wire.user(user)]);
    let cancel = AtomicBool::new(false);
    match stream(http, p, body, &cancel, &|_| {})
        .await
        .map_err(AppError::Internal)?
    {
        Streamed::Turn(t) => {
            let text = assistant_text(&t.assistant);
            if text.trim().is_empty() {
                return Err(AppError::Internal(format!("{} n'a rien répondu", p.label)));
            }
            Ok(text)
        }
        Streamed::Cancelled(t) => Ok(t),
    }
}

fn retry_wait(e: &HttpError) -> Option<Duration> {
    match e {
        HttpError::Status {
            code, retry_after, ..
        } if *code == 429 || *code >= 500 => {
            Some(Duration::from_secs(retry_after.unwrap_or(2).min(10)))
        }
        _ => None,
    }
}

fn detail(body: &str) -> String {
    let parsed: Option<Value> = serde_json::from_str(body).ok();
    let msg = parsed
        .as_ref()
        .and_then(|v| {
            v["error"]["message"]
                .as_str()
                .or_else(|| v["message"].as_str())
                .or_else(|| v["error"].as_str())
                .map(str::to_string)
        })
        .unwrap_or_else(|| body.trim().to_string());
    msg.chars().take(300).collect()
}

pub fn describe_error(p: &Provider, e: HttpError) -> String {
    let label = p.label;
    match e {
        HttpError::Status {
            code: 401 | 403, ..
        } => {
            format!("Clé refusée par {label}. Vérifiez-la dans Réglages → Assistant IA.")
        }
        HttpError::Status { code: 429, .. } => {
            format!("Limite atteinte chez {label}. Réessayez dans un instant.")
        }
        HttpError::Status {
            code: 404, message, ..
        } => format!(
            "{label} ne trouve pas le modèle « {} » ou l'adresse. {}",
            p.model,
            detail(&message)
        ),
        HttpError::Status { code, message, .. } if (400..500).contains(&code) => {
            format!("{label} a refusé la demande : {}", detail(&message))
        }
        HttpError::Status { code, .. } => {
            format!("{label} est indisponible pour le moment (erreur {code}). Réessayez plus tard.")
        }
        HttpError::Connect(_) => {
            let hint = match p.kind {
                ProviderKind::Ollama => " Ollama est-il lancé ?",
                ProviderKind::Custom => " Vérifiez l'adresse du service.",
                _ => " Vérifiez votre connexion internet.",
            };
            format!("Impossible de joindre {label}.{hint}")
        }
        HttpError::Other(m) => format!("La connexion avec {label} a été coupée ({m})."),
    }
}

fn text_message(kind: ProviderKind, text: &str) -> Value {
    match kind {
        ProviderKind::Anthropic => {
            json!({"role": "assistant", "content": [{"type": "text", "text": text}]})
        }
        _ => json!({"role": "assistant", "content": text}),
    }
}

fn is_empty_assistant(v: &Value) -> bool {
    let no_calls = v["tool_calls"]
        .as_array()
        .map(|a| a.is_empty())
        .unwrap_or(true);
    let empty_content = match &v["content"] {
        Value::Null => true,
        Value::String(s) => s.is_empty(),
        Value::Array(a) => a.is_empty(),
        _ => false,
    };
    no_calls && empty_content
}

/// The visible text of a message in either format.
pub fn assistant_text(v: &Value) -> String {
    match &v["content"] {
        Value::String(s) => s.clone(),
        Value::Array(blocks) => blocks
            .iter()
            .filter(|b| b["type"] == "text")
            .filter_map(|b| b["text"].as_str())
            .collect::<Vec<_>>()
            .join(""),
        _ => String::new(),
    }
}

/// One grey line in the chat for a read tool.
pub fn tool_label(name: &str, args: &Value) -> String {
    let s = |k: &str| args[k].as_str().unwrap_or("").trim().to_string();
    match name {
        "list_projects" => "A listé les projets".into(),
        "get_project" => "A consulté le projet".into(),
        "list_dir" if s("path").is_empty() => "A listé le dossier du projet".into(),
        "list_dir" => format!("A listé {}/", s("path").trim_end_matches('/')),
        "find_files" => format!("A cherché les fichiers « {} »", s("query")),
        "search_in_files" => format!("A cherché « {} » dans les fichiers", s("query")),
        "read_file" => format!("A lu {}", s("path")),
        "get_environment" => "A consulté l'environnement du projet".into(),
        "list_runs" => "A consulté les dernières commandes".into(),
        "get_run_output" => "A lu la sortie d'une commande".into(),
        "git_status" => "A consulté l'état Git".into(),
        "list_snippets" => "A consulté les snippets".into(),
        other => other.to_string(),
    }
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UiMessage {
    /// "user", "assistant" or "tool".
    pub role: String,
    pub text: String,
    pub error: bool,
}

/// Turns stored provider messages into what the chat shows.
pub fn ui_messages(msgs: &[StoredMessage]) -> Vec<UiMessage> {
    let mut names: HashMap<String, String> = HashMap::new();
    let mut out = vec![];
    let push = |out: &mut Vec<UiMessage>, role: &str, text: String, error: bool| {
        if !text.trim().is_empty() {
            out.push(UiMessage {
                role: role.into(),
                text,
                error,
            });
        }
    };
    let result = |out: &mut Vec<UiMessage>,
                  names: &HashMap<String, String>,
                  id: &str,
                  content: &str,
                  error: bool| {
        // Reads already have their line; writes show what happened.
        if names.get(id).map(|n| tools::is_write(n)).unwrap_or(false) {
            let text = content
                .strip_prefix("Erreur : ")
                .unwrap_or(content)
                .to_string();
            out.push(UiMessage {
                role: "tool".into(),
                text,
                error,
            });
        }
    };
    for m in msgs {
        let r = &m.raw;
        match r["role"].as_str().unwrap_or("") {
            "user" => match &r["content"] {
                Value::String(s) => push(&mut out, "user", s.clone(), false),
                Value::Array(blocks) => {
                    for b in blocks {
                        match b["type"].as_str() {
                            Some("tool_result") => result(
                                &mut out,
                                &names,
                                b["tool_use_id"].as_str().unwrap_or(""),
                                b["content"].as_str().unwrap_or(""),
                                b["is_error"].as_bool().unwrap_or(false),
                            ),
                            Some("text") => push(
                                &mut out,
                                "user",
                                b["text"].as_str().unwrap_or("").into(),
                                false,
                            ),
                            _ => {}
                        }
                    }
                }
                _ => {}
            },
            "assistant" => {
                push(&mut out, "assistant", assistant_text(r), false);
                let mut calls: Vec<(String, String, Value)> = vec![];
                for b in r["content"].as_array().into_iter().flatten() {
                    if b["type"] == "tool_use" {
                        calls.push((
                            b["id"].as_str().unwrap_or("").into(),
                            b["name"].as_str().unwrap_or("").into(),
                            b["input"].clone(),
                        ));
                    }
                }
                for tc in r["tool_calls"].as_array().into_iter().flatten() {
                    let args = tc["function"]["arguments"]
                        .as_str()
                        .and_then(|a| serde_json::from_str(a).ok())
                        .unwrap_or(Value::Null);
                    calls.push((
                        tc["id"].as_str().unwrap_or("").into(),
                        tc["function"]["name"].as_str().unwrap_or("").into(),
                        args,
                    ));
                }
                for (id, name, args) in calls {
                    if !tools::is_write(&name) {
                        push(&mut out, "tool", tool_label(&name, &args), false);
                    }
                    names.insert(id, name);
                }
            }
            "tool" => {
                let content = r["content"].as_str().unwrap_or("");
                result(
                    &mut out,
                    &names,
                    r["tool_call_id"].as_str().unwrap_or(""),
                    content,
                    content.starts_with("Erreur : "),
                );
            }
            _ => {}
        }
    }
    out
}
