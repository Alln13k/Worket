use std::collections::VecDeque;
use std::sync::atomic::AtomicBool;
use std::sync::Mutex;

use serde_json::{json, Value};
use tempfile::tempdir;

use super::agent::{ui_messages, Agent, AgentEvent, Provider};
use super::http::{Body, HttpError, HttpRequest, Transport};
use super::providers::ProviderKind;
use super::store;
use crate::database::Db;
use crate::notes;
use crate::test_support::project;

enum Fake {
    Sse(String),
    Status(u16, Option<u64>),
    Connect,
}

#[derive(Default)]
struct FakeHttp {
    script: Mutex<VecDeque<Fake>>,
    requests: Mutex<Vec<Value>>,
}

struct FakeBody(Option<Vec<u8>>);

impl Body for FakeBody {
    async fn chunk(&mut self) -> Result<Option<Vec<u8>>, HttpError> {
        Ok(self.0.take())
    }
}

impl Transport for FakeHttp {
    type Body = FakeBody;
    async fn post(&self, req: HttpRequest) -> Result<FakeBody, HttpError> {
        self.requests.lock().unwrap().push(req.body);
        match self.script.lock().unwrap().pop_front() {
            Some(Fake::Sse(s)) => Ok(FakeBody(Some(s.into_bytes()))),
            Some(Fake::Status(code, retry_after)) => Err(HttpError::Status {
                code,
                message: "{\"error\":{\"message\":\"nope\"}}".into(),
                retry_after,
            }),
            Some(Fake::Connect) | None => Err(HttpError::Connect("refused".into())),
        }
    }
    async fn get(&self, _url: &str, _headers: &[(String, String)]) -> Result<Value, HttpError> {
        Ok(json!({"data": [{"id": "m1"}]}))
    }
}

fn text(t: &str) -> Fake {
    Fake::Sse(format!(
        "data: {}\n\ndata: [DONE]\n\n",
        json!({"choices": [{"index": 0, "delta": {"content": t}, "finish_reason": "stop"}]})
    ))
}

fn calls(list: &[(&str, &str, &str)]) -> Fake {
    let tc: Vec<Value> = list
        .iter()
        .enumerate()
        .map(|(i, (id, name, args))| {
            json!({"index": i, "id": id, "type": "function", "function": {"name": name, "arguments": args}})
        })
        .collect();
    Fake::Sse(format!(
        "data: {}\n\ndata: [DONE]\n\n",
        json!({"choices": [{"index": 0, "delta": {"tool_calls": tc}, "finish_reason": "tool_calls"}]})
    ))
}

struct Env {
    db: Db,
    http: FakeHttp,
    conv: String,
    pid: String,
    _dir: tempfile::TempDir,
    events: Mutex<Vec<AgentEvent>>,
    cancel: AtomicBool,
}

fn env(script: Vec<Fake>) -> Env {
    let dir = tempdir().unwrap();
    std::fs::write(dir.path().join("README.md"), "# Atelier\n").unwrap();
    let db = Db::open_in_memory().unwrap();
    let p = project(&db, dir.path(), "Atelier");
    let conv = db
        .with(|c| store::create_conversation(c, Some(&p.id), "openai", "gpt-x"))
        .unwrap();
    Env {
        db,
        http: FakeHttp {
            script: Mutex::new(script.into()),
            requests: Mutex::default(),
        },
        conv: conv.id,
        pid: p.id,
        _dir: dir,
        events: Mutex::default(),
        cancel: AtomicBool::new(false),
    }
}

impl Env {
    fn with_agent<R>(&self, f: impl FnOnce(&Agent<'_, FakeHttp>) -> R) -> R {
        let emit = |e: AgentEvent| self.events.lock().unwrap().push(e);
        let agent = Agent {
            db: &self.db,
            http: &self.http,
            provider: Provider {
                kind: ProviderKind::OpenAi,
                label: "OpenAI",
                base: "http://fake".into(),
                key: Some("k".into()),
                model: "gpt-x".into(),
            },
            cancel: &self.cancel,
            emit: &emit,
            launch: None,
        };
        f(&agent)
    }
    fn send(&self, t: &str) -> crate::error::AppResult<()> {
        self.with_agent(|a| tauri::async_runtime::block_on(a.send(&self.conv, t)))
    }
    fn resolve(&self, approve: bool) -> crate::error::AppResult<()> {
        self.with_agent(|a| tauri::async_runtime::block_on(a.resolve(&self.conv, approve)))
    }
    fn raws(&self) -> Vec<Value> {
        self.db
            .with(|c| store::messages(c, &self.conv))
            .unwrap()
            .into_iter()
            .map(|m| m.raw)
            .collect()
    }
    fn pending(&self) -> Option<Value> {
        self.db.with(|c| store::get(c, &self.conv)).unwrap().pending
    }
    fn take_events(&self) -> Vec<AgentEvent> {
        std::mem::take(&mut self.events.lock().unwrap())
    }
    fn requests(&self) -> Vec<Value> {
        self.http.requests.lock().unwrap().clone()
    }
}

#[test]
fn read_tool_then_text() {
    let e = env(vec![
        calls(&[("c1", "read_file", r#"{"path":"README.md"}"#)]),
        text("C'est Atelier."),
    ]);
    e.send("Que dit le README ?").unwrap();
    let ev = e.take_events();
    assert!(ev
        .iter()
        .any(|x| matches!(x, AgentEvent::Tool { name, .. } if name == "read_file")));
    assert!(ev
        .iter()
        .any(|x| matches!(x, AgentEvent::Text { delta } if delta == "C'est Atelier.")));
    assert_eq!(ev.last(), Some(&AgentEvent::Done));
    let raws = e.raws();
    assert_eq!(raws.len(), 4);
    assert_eq!(
        raws[0],
        json!({"role": "user", "content": "Que dit le README ?"})
    );
    assert_eq!(raws[2]["role"], "tool");
    assert!(raws[2]["content"].as_str().unwrap().contains("# Atelier"));
    // The second request carries the tool result, and the system prompt names the project.
    let reqs = e.requests();
    assert_eq!(reqs.len(), 2);
    assert!(reqs[0]["messages"][0]["content"]
        .as_str()
        .unwrap()
        .contains("Atelier"));
    assert_eq!(reqs[1]["messages"].as_array().unwrap().len(), 4);
    // Title comes from the first message.
    let conv = e.db.with(|c| store::get(c, &e.conv)).unwrap();
    assert_eq!(conv.title, "Que dit le README ?");
}

#[test]
fn write_waits_for_approval_then_runs() {
    let e = env(vec![
        calls(&[("c1", "add_note", r#"{"title":"Idée","body":"Export PDF"}"#)]),
        text("Note ajoutée."),
    ]);
    e.send("Note l'idée d'export").unwrap();
    let ev = e.take_events();
    assert!(matches!(ev.last(), Some(AgentEvent::Pending { action }) if action.name == "add_note"));
    assert!(e.pending().is_some());
    assert_eq!(e.raws().len(), 2, "no tool result before the user decides");
    assert!(e
        .db
        .with(|c| notes::list(c, Some(&e.pid), 10))
        .unwrap()
        .is_empty());
    // Sending again while an action waits is refused.
    assert!(e.send("autre chose").is_err());

    e.resolve(true).unwrap();
    assert_eq!(e.take_events().last(), Some(&AgentEvent::Done));
    assert!(e.pending().is_none());
    let notes = e.db.with(|c| notes::list(c, Some(&e.pid), 10)).unwrap();
    assert_eq!(notes[0].title, "Idée");
    let raws = e.raws();
    assert_eq!(raws[2]["tool_call_id"], "c1");
    assert_eq!(raws[3]["content"], "Note ajoutée.");
    // Resolving twice is an error: nothing is pending any more.
    assert!(e.resolve(true).is_err());
}

#[test]
fn refusal_is_stored_and_the_model_continues() {
    let e = env(vec![
        calls(&[("c1", "delete_path", r#"{"path":"README.md"}"#)]),
        text("D'accord, je ne supprime rien."),
    ]);
    e.send("Supprime le README").unwrap();
    e.resolve(false).unwrap();
    assert!(e._dir.path().join("README.md").exists());
    let raws = e.raws();
    let result = raws[2]["content"].as_str().unwrap();
    assert!(result.contains("refusé"), "{result}");
    assert_eq!(e.requests().len(), 2);
}

#[test]
fn mixed_turn_gives_one_result_per_call_in_order() {
    let e = env(vec![
        calls(&[
            ("c1", "read_file", r#"{"path":"README.md"}"#),
            ("c2", "create_folder", r#"{"path":"docs"}"#),
            ("c3", "list_dir", r#"{"path":""}"#),
        ]),
        text("Fini."),
    ]);
    e.send("Range le projet").unwrap();
    assert!(matches!(
        e.take_events().last(),
        Some(AgentEvent::Pending { .. })
    ));
    // The read that came before the write has run but nothing is stored yet.
    assert_eq!(e.raws().len(), 2);
    e.resolve(true).unwrap();
    assert!(e._dir.path().join("docs").is_dir());
    let raws = e.raws();
    let ids: Vec<&str> = raws[2..5]
        .iter()
        .map(|r| r["tool_call_id"].as_str().unwrap())
        .collect();
    assert_eq!(ids, ["c1", "c2", "c3"]);
    assert!(raws[4]["content"].as_str().unwrap().contains("docs/"));
    assert_eq!(raws[5]["content"], "Fini.");
}

#[test]
fn second_write_in_the_same_turn_waits_too() {
    let e = env(vec![
        calls(&[
            ("c1", "create_folder", r#"{"path":"a"}"#),
            ("c2", "create_folder", r#"{"path":"b"}"#),
        ]),
        text("OK"),
    ]);
    e.send("Crée a et b").unwrap();
    e.resolve(true).unwrap();
    assert!(
        matches!(e.take_events().last(), Some(AgentEvent::Pending { action }) if action.args["path"] == "b")
    );
    e.resolve(false).unwrap();
    assert!(e._dir.path().join("a").is_dir());
    assert!(!e._dir.path().join("b").exists());
    assert_eq!(e.raws().len(), 5);
}

#[test]
fn stops_after_twelve_model_calls() {
    let script = (0..20)
        .map(|i| calls(&[(&format!("c{i}"), "list_dir", r#"{"path":""}"#)]))
        .collect();
    let e = env(script);
    e.send("Boucle").unwrap();
    assert_eq!(e.requests().len(), 12);
    assert!(
        matches!(e.take_events().last(), Some(AgentEvent::Error { message }) if message.contains("12"))
    );
}

#[test]
fn invalid_arguments_and_cut_answers_do_not_run_tools() {
    let e = env(vec![
        calls(&[("c1", "create_folder", r#"{"path": "#)]),
        text("Pardon."),
    ]);
    e.send("Crée un dossier").unwrap();
    let raws = e.raws();
    assert!(raws[2]["content"]
        .as_str()
        .unwrap()
        .contains("INVALID_JSON"));
    assert!(e.pending().is_none());

    let cut = Fake::Sse(format!(
        "data: {}\n\n",
        json!({"choices": [{"index": 0, "delta": {"tool_calls": [{"index": 0, "id": "c9", "function": {"name": "create_folder", "arguments": "{\"path\":\"z\"}"}}]}, "finish_reason": "length"}]})
    ));
    let e = env(vec![cut, text("…")]);
    e.send("x").unwrap();
    assert!(!e._dir.path().join("z").exists());
    assert!(e.pending().is_none());
}

#[test]
fn provider_errors_are_readable_and_429_is_retried_once() {
    let e = env(vec![Fake::Status(401, None)]);
    e.send("Salut").unwrap();
    assert!(
        matches!(e.take_events().last(), Some(AgentEvent::Error { message }) if message.contains("Clé refusée par OpenAI"))
    );

    let e = env(vec![Fake::Status(429, Some(0)), text("Bonjour")]);
    e.send("Salut").unwrap();
    assert_eq!(e.take_events().last(), Some(&AgentEvent::Done));
    assert_eq!(e.requests().len(), 2);

    let e = env(vec![Fake::Status(429, Some(0)), Fake::Status(429, Some(0))]);
    e.send("Salut").unwrap();
    assert!(
        matches!(e.take_events().last(), Some(AgentEvent::Error { message }) if message.contains("Limite"))
    );

    let e = env(vec![Fake::Connect]);
    e.send("Salut").unwrap();
    assert!(
        matches!(e.take_events().last(), Some(AgentEvent::Error { message }) if message.contains("Impossible de joindre OpenAI"))
    );
}

#[test]
fn ui_history_shows_text_tools_and_actions() {
    let e = env(vec![
        calls(&[
            ("c1", "read_file", r#"{"path":"README.md"}"#),
            ("c2", "create_folder", r#"{"path":"docs"}"#),
        ]),
        text("Voilà."),
    ]);
    e.send("Lis et crée docs").unwrap();
    e.resolve(true).unwrap();
    let msgs = e.db.with(|c| store::messages(c, &e.conv)).unwrap();
    let ui = ui_messages(&msgs);
    let summary: Vec<(String, String)> = ui
        .iter()
        .map(|m| (m.role.clone(), m.text.clone()))
        .collect();
    assert_eq!(summary[0], ("user".into(), "Lis et crée docs".into()));
    assert_eq!(summary[1], ("tool".into(), "A lu README.md".into()));
    assert_eq!(summary[2].0, "tool");
    assert!(summary[2].1.contains("docs"));
    assert_eq!(summary[3], ("assistant".into(), "Voilà.".into()));
    assert_eq!(summary.len(), 4);
}

#[test]
fn run_command_runs_only_after_approval_through_the_launcher() {
    let e = env(vec![
        calls(&[(
            "c1",
            "run_command",
            r#"{"command":"npm run build","cwd":"","reason":"vérifier le build"}"#,
        )]),
        text("Lancé."),
    ]);
    e.send("Lance le build").unwrap();
    let ev = e.take_events();
    let Some(AgentEvent::Pending { action }) = ev.last() else {
        panic!("expected a pending action, got {ev:?}");
    };
    assert_eq!(action.title, "Lancer `npm run build`");
    assert!(action
        .details
        .iter()
        .any(|d| d == "Commande exacte : npm run build"));

    let launched: Mutex<Vec<(String, String, String)>> = Mutex::default();
    let launch = |pid: &str, cmd: &str, cwd: &str| {
        launched
            .lock()
            .unwrap()
            .push((pid.to_string(), cmd.to_string(), cwd.to_string()));
        Ok("Commande lancée (exécution r1).".to_string())
    };
    let emit = |ev: AgentEvent| e.events.lock().unwrap().push(ev);
    let agent = Agent {
        db: &e.db,
        http: &e.http,
        provider: Provider {
            kind: ProviderKind::OpenAi,
            label: "OpenAI",
            base: "http://fake".into(),
            key: Some("k".into()),
            model: "gpt-x".into(),
        },
        cancel: &e.cancel,
        emit: &emit,
        launch: Some(&launch),
    };
    tauri::async_runtime::block_on(agent.resolve(&e.conv, true)).unwrap();
    assert_eq!(
        *launched.lock().unwrap(),
        vec![(e.pid.clone(), "npm run build".to_string(), String::new())]
    );
    assert_eq!(e.raws()[2]["content"], "Commande lancée (exécution r1).");
}

#[test]
fn run_command_without_a_launcher_is_reported_not_run() {
    let e = env(vec![
        calls(&[("c1", "run_command", r#"{"command":"npm test"}"#)]),
        text("D'accord."),
    ]);
    e.send("Lance les tests").unwrap();
    e.resolve(true).unwrap();
    assert_eq!(
        e.raws()[2]["content"],
        "Erreur : Impossible de lancer une commande ici"
    );
}
