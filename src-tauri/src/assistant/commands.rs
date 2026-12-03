//! Tauri commands for the assistant. API keys go in and never come back out.

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use serde::Serialize;
use tauri::ipc::Channel;
use tauri::State;

use super::agent::{self, Agent, AgentEvent, Provider, UiMessage};
use super::http::{Http, Transport};
use super::keys::{self, KeyStore};
use super::providers::{self, Preset, ProviderKind, PRESETS};
use super::store::{self, Conversation};
use crate::error::{AppError, AppResult};
use crate::settings;
use crate::state::AppState;

/// Assistant part of the app state.
pub struct AssistantState {
    pub keys: Box<dyn KeyStore>,
    pub http: Http,
    running: Mutex<HashMap<String, Arc<AtomicBool>>>,
}

impl AssistantState {
    pub fn new() -> Self {
        Self::with_keys(keys::system())
    }

    pub fn with_keys(keys: Box<dyn KeyStore>) -> Self {
        AssistantState {
            keys,
            http: Http::new(),
            running: Mutex::default(),
        }
    }

    /// Marks a conversation as busy until the guard is dropped.
    fn start(&self, conversation_id: &str) -> AppResult<RunGuard<'_>> {
        let mut map = self
            .running
            .lock()
            .map_err(|_| AppError::Internal("verrou".into()))?;
        if map.contains_key(conversation_id) {
            return Err(AppError::Conflict("Une réponse est déjà en cours".into()));
        }
        let flag = Arc::new(AtomicBool::new(false));
        map.insert(conversation_id.to_string(), flag.clone());
        Ok(RunGuard {
            state: self,
            id: conversation_id.to_string(),
            flag,
        })
    }
}

impl Default for AssistantState {
    fn default() -> Self {
        Self::new()
    }
}

struct RunGuard<'a> {
    state: &'a AssistantState,
    id: String,
    flag: Arc<AtomicBool>,
}

impl Drop for RunGuard<'_> {
    fn drop(&mut self) {
        if let Ok(mut map) = self.state.running.lock() {
            map.remove(&self.id);
        }
    }
}

fn kind(id: &str) -> AppResult<ProviderKind> {
    ProviderKind::parse(id).ok_or_else(|| AppError::invalid("Fournisseur d'IA inconnu"))
}

fn provider(state: &AppState, id: &str, model: &str) -> AppResult<Provider> {
    let kind = kind(id)?;
    let preset = kind.preset();
    let s = state.db.with(settings::get_all)?;
    let base = providers::base_url(kind, s.ai_base_url.as_deref())?;
    let key = state.assistant.keys.get(kind.id());
    if preset.needs_key && key.is_none() {
        return Err(AppError::invalid(format!(
            "Ajoutez votre clé {} dans Réglages → Assistant IA",
            preset.label
        )));
    }
    Ok(Provider {
        kind,
        label: preset.label,
        base,
        key,
        model: model.to_string(),
    })
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProviderInfo {
    #[serde(flatten)]
    pub preset: &'static Preset,
    pub has_key: bool,
}

#[tauri::command]
pub fn assistant_providers(state: State<'_, AppState>) -> Vec<ProviderInfo> {
    PRESETS
        .iter()
        .map(|p| ProviderInfo {
            preset: p,
            has_key: state.assistant.keys.get(p.kind.id()).is_some(),
        })
        .collect()
}

#[tauri::command]
pub fn assistant_key_set(
    state: State<'_, AppState>,
    provider: String,
    key: String,
) -> AppResult<()> {
    let kind = kind(&provider)?;
    let key = key.trim();
    if key.is_empty() || key.len() > 500 || key.chars().any(char::is_whitespace) {
        return Err(AppError::invalid("Cette clé n'a pas un format valide"));
    }
    state.assistant.keys.set(kind.id(), key)
}

#[tauri::command]
pub fn assistant_key_delete(state: State<'_, AppState>, provider: String) -> AppResult<()> {
    state.assistant.keys.delete(kind(&provider)?.id())
}

#[tauri::command]
pub async fn assistant_models(
    state: State<'_, AppState>,
    provider: String,
) -> AppResult<Vec<String>> {
    let p = self::provider(&state, &provider, "")?;
    let v = state
        .assistant
        .http
        .get(
            &providers::models_url(p.kind, &p.base),
            &providers::headers(p.kind, p.key.as_deref()),
        )
        .await
        .map_err(|e| AppError::Internal(agent::describe_error(&p, e)))?;
    Ok(providers::parse_models(&v))
}

#[tauri::command]
pub async fn assistant_test(
    state: State<'_, AppState>,
    provider: String,
    model: String,
) -> AppResult<String> {
    let model = model.trim();
    if model.is_empty() {
        return Err(AppError::invalid("Choisissez un modèle"));
    }
    let p = self::provider(&state, &provider, model)?;
    agent::complete(
        &state.assistant.http,
        &p,
        "Réponds en un seul mot.",
        "Réponds simplement : OK",
    )
    .await
}

#[tauri::command]
pub fn assistant_conversations(
    state: State<'_, AppState>,
    project_id: Option<String>,
) -> AppResult<Vec<Conversation>> {
    state
        .db
        .with(|c| store::list_conversations(c, project_id.as_deref()))
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConversationView {
    pub conversation: Conversation,
    pub messages: Vec<UiMessage>,
}

#[tauri::command]
pub fn assistant_conversation(
    state: State<'_, AppState>,
    id: String,
) -> AppResult<ConversationView> {
    state.db.with(|c| {
        let conversation = store::get(c, &id)?;
        let messages = agent::ui_messages(&store::messages(c, &id)?);
        Ok(ConversationView {
            conversation,
            messages,
        })
    })
}

#[tauri::command]
pub fn assistant_new(
    state: State<'_, AppState>,
    project_id: Option<String>,
) -> AppResult<Conversation> {
    let s = state.db.with(settings::get_all)?;
    let provider = s.ai_provider.filter(|p| !p.is_empty()).ok_or_else(|| {
        AppError::invalid("Choisissez un fournisseur dans Réglages → Assistant IA")
    })?;
    let model = s
        .ai_model
        .filter(|m| !m.is_empty())
        .ok_or_else(|| AppError::invalid("Choisissez un modèle dans Réglages → Assistant IA"))?;
    state
        .db
        .with(|c| store::create_conversation(c, project_id.as_deref(), &provider, &model))
}

#[tauri::command]
pub fn assistant_delete(state: State<'_, AppState>, id: String) -> AppResult<()> {
    state.db.with(|c| store::delete_conversation(c, &id))
}

#[tauri::command]
pub async fn assistant_send(
    state: State<'_, AppState>,
    conversation_id: String,
    text: String,
    on_event: Channel<AgentEvent>,
) -> AppResult<()> {
    run(&state, &conversation_id, on_event, Run::Send(text)).await
}

#[tauri::command]
pub async fn assistant_resolve(
    state: State<'_, AppState>,
    conversation_id: String,
    approve: bool,
    on_event: Channel<AgentEvent>,
) -> AppResult<()> {
    run(&state, &conversation_id, on_event, Run::Resolve(approve)).await
}

#[tauri::command]
pub fn assistant_cancel(state: State<'_, AppState>, conversation_id: String) {
    if let Ok(map) = state.assistant.running.lock() {
        if let Some(flag) = map.get(&conversation_id) {
            flag.store(true, Ordering::Relaxed);
        }
    }
}

enum Run {
    Send(String),
    Resolve(bool),
}

async fn run(
    state: &AppState,
    conversation_id: &str,
    channel: Channel<AgentEvent>,
    what: Run,
) -> AppResult<()> {
    let conv = state.db.with(|c| store::get(c, conversation_id))?;
    let provider = provider(state, &conv.provider, &conv.model)?;
    let guard = state.assistant.start(conversation_id)?;
    let emit = move |e: AgentEvent| {
        let _ = channel.send(e);
    };
    let launch: &crate::assistant::tools::Launcher =
        &|project_id: &str, command: &str, cwd: &str| {
            crate::runner::commands::start(
            state,
            project_id,
            "",
            command,
            Some(cwd.to_string()),
            Some("other".into()),
            None,
        )
        .map(|r| {
            format!(
                "Commande lancée par l'utilisateur (exécution {}). Elle tourne dans l'onglet Développement ; \
                 consulte sa sortie avec get_run_output quand elle sera terminée. Ne suppose pas qu'elle a réussi.",
                r.id
            )
        })
        .map_err(|e| e.to_string())
        };
    let agent = Agent {
        db: &state.db,
        http: &state.assistant.http,
        provider,
        cancel: &guard.flag,
        emit: &emit,
        launch: Some(launch),
    };
    match what {
        Run::Send(text) => agent.send(conversation_id, &text).await,
        Run::Resolve(approve) => agent.resolve(conversation_id, approve).await,
    }
}
