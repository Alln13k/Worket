//! Talks to AI providers. Two wire formats: OpenAI-compatible chat
//! completions (most providers) and the Anthropic Messages API.

pub mod anthropic;
pub mod openai;
pub mod sse;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::assistant::tools::ToolDef;
use crate::error::{AppError, AppResult};
use sse::SseEvent;

pub const ANTHROPIC_VERSION: &str = "2026-10-21";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum ProviderKind {
    OpenAi,
    Groq,
    Anthropic,
    Gemini,
    Mistral,
    OpenRouter,
    Ollama,
    Custom,
}

impl ProviderKind {
    pub fn id(self) -> &'static str {
        match self {
            Self::OpenAi => "openai",
            Self::Groq => "groq",
            Self::Anthropic => "anthropic",
            Self::Gemini => "gemini",
            Self::Mistral => "mistral",
            Self::OpenRouter => "openrouter",
            Self::Ollama => "ollama",
            Self::Custom => "custom",
        }
    }

    pub fn parse(id: &str) -> Option<Self> {
        PRESETS.iter().map(|p| p.kind).find(|k| k.id() == id)
    }

    pub fn preset(self) -> &'static Preset {
        PRESETS
            .iter()
            .find(|p| p.kind == self)
            .expect("every kind has a preset")
    }
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Preset {
    #[serde(rename = "id")]
    pub kind: ProviderKind,
    pub label: &'static str,
    /// Empty for "custom": the user gives it.
    pub base_url: &'static str,
    pub needs_key: bool,
    /// The user can change the address (custom, Ollama on another PC).
    pub editable_url: bool,
    pub default_model: Option<&'static str>,
    pub key_hint: &'static str,
}

pub const PRESETS: &[Preset] = &[
    Preset {
        kind: ProviderKind::OpenAi,
        label: "OpenAI",
        base_url: "https://api.openai.com/v1",
        needs_key: true,
        editable_url: false,
        default_model: None,
        key_hint: "platform.openai.com → API keys",
    },
    Preset {
        kind: ProviderKind::Groq,
        label: "Groq",
        base_url: "https://api.groq.com/openai/v1",
        needs_key: true,
        editable_url: false,
        default_model: None,
        key_hint: "console.groq.com → API Keys",
    },
    Preset {
        kind: ProviderKind::Anthropic,
        label: "Anthropic (Claude)",
        base_url: "https://api.anthropic.com/v1",
        needs_key: true,
        editable_url: false,
        default_model: Some("claude-opus-5-5"),
        key_hint: "platform.claude.com → API keys",
    },
    Preset {
        kind: ProviderKind::Gemini,
        label: "Google Gemini",
        base_url: "https://generativelanguage.googleapis.com/v1beta/openai",
        needs_key: true,
        editable_url: false,
        default_model: None,
        key_hint: "aistudio.google.com → Get API key",
    },
    Preset {
        kind: ProviderKind::Mistral,
        label: "Mistral",
        base_url: "https://api.mistral.ai/v1",
        needs_key: true,
        editable_url: false,
        default_model: None,
        key_hint: "console.mistral.ai → API Keys",
    },
    Preset {
        kind: ProviderKind::OpenRouter,
        label: "OpenRouter",
        base_url: "https://openrouter.ai/api/v1",
        needs_key: true,
        editable_url: false,
        default_model: None,
        key_hint: "openrouter.ai → Keys",
    },
    Preset {
        kind: ProviderKind::Ollama,
        label: "Ollama (sur votre PC)",
        base_url: "http://localhost:11434/v1",
        needs_key: false,
        editable_url: true,
        default_model: None,
        key_hint: "",
    },
    Preset {
        kind: ProviderKind::Custom,
        label: "Compatible OpenAI",
        base_url: "",
        needs_key: false,
        editable_url: true,
        default_model: None,
        key_hint: "Clé facultative selon le service",
    },
];

/// Something the UI shows while the answer streams.
#[derive(Debug, Clone, PartialEq)]
pub enum StreamEvent {
    Text(String),
    Error(String),
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ToolCall {
    pub id: String,
    pub name: String,
    pub args: Value,
    /// The raw arguments when they were not valid JSON (the tool must not run).
    pub invalid: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stop {
    End,
    ToolUse,
    MaxTokens,
    Refusal,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Turn {
    /// The assistant message exactly as it goes back into the history.
    pub assistant: Value,
    pub calls: Vec<ToolCall>,
    pub stop: Stop,
}

/// One provider's message format. A fresh value parses one streamed answer.
pub trait Wire: Send {
    fn user(&self, text: &str) -> Value;
    /// (call id, content, is_error) → messages to append to the history.
    fn tool_results(&self, results: &[(String, String, bool)]) -> Vec<Value>;
    fn request(&self, model: &str, system: &str, tools: &[ToolDef], history: &[Value]) -> Value;
    fn parse(&mut self, event: &SseEvent) -> Vec<StreamEvent>;
    fn finish(self: Box<Self>) -> Turn;
}

pub fn wire(kind: ProviderKind) -> Box<dyn Wire> {
    match kind {
        ProviderKind::Anthropic => Box::<anthropic::AnthropicWire>::default(),
        _ => Box::<openai::OpenAiWire>::default(),
    }
}

/// The address to call, from the preset or the user's own (custom, Ollama).
pub fn base_url(kind: ProviderKind, user: Option<&str>) -> AppResult<String> {
    let p = kind.preset();
    let chosen = match user.map(str::trim).filter(|u| !u.is_empty()) {
        Some(u) if p.editable_url => u,
        _ => p.base_url,
    };
    if chosen.is_empty() {
        return Err(AppError::invalid(
            "Indiquez l'adresse du service dans Réglages → Assistant IA",
        ));
    }
    Ok(chosen.trim_end_matches('/').to_string())
}

pub fn chat_url(kind: ProviderKind, base: &str) -> String {
    match kind {
        ProviderKind::Anthropic => format!("{base}/messages"),
        _ => format!("{base}/chat/completions"),
    }
}

pub fn models_url(kind: ProviderKind, base: &str) -> String {
    match kind {
        ProviderKind::Anthropic => format!("{base}/models?limit=1000"),
        _ => format!("{base}/models"),
    }
}

pub fn headers(kind: ProviderKind, key: Option<&str>) -> Vec<(String, String)> {
    let mut h = vec![("content-type".to_string(), "application/json".to_string())];
    let key = key.map(str::trim).filter(|k| !k.is_empty());
    match kind {
        ProviderKind::Anthropic => {
            if let Some(k) = key {
                h.push(("x-api-key".into(), k.into()));
            }
            h.push(("anthropic-version".into(), ANTHROPIC_VERSION.into()));
        }
        _ => {
            if let Some(k) = key {
                h.push(("authorization".into(), format!("Bearer {k}")));
            }
            if kind == ProviderKind::OpenRouter {
                h.push(("x-title".into(), "Worket".into()));
            }
        }
    }
    h
}

/// Models that cannot chat (embeddings, speech, images…) are left out.
pub fn parse_models(v: &Value) -> Vec<String> {
    const SKIP: &[&str] = &[
        "embed",
        "whisper",
        "tts",
        "dall-e",
        "moderation",
        "transcribe",
        "image",
        "audio",
        "realtime",
        "rerank",
    ];
    let mut out: Vec<String> = v["data"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|m| m["id"].as_str())
        .map(|id| id.strip_prefix("models/").unwrap_or(id).to_string())
        .filter(|id| {
            let l = id.to_lowercase();
            !SKIP.iter().any(|s| l.contains(s))
        })
        .collect();
    out.sort();
    out.dedup();
    out
}

/// Parses a JSON object of tool arguments strictly; an empty string means `{}`.
pub(crate) fn parse_args(raw: &str) -> (Value, Option<String>) {
    if raw.trim().is_empty() {
        return (Value::Object(Default::default()), None);
    }
    match serde_json::from_str::<Value>(raw) {
        Ok(v @ Value::Object(_)) => (v, None),
        _ => (Value::Object(Default::default()), Some(raw.to_string())),
    }
}

#[cfg(test)]
mod tests;
