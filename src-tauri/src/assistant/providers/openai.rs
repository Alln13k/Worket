//! OpenAI-compatible `chat/completions` (OpenAI, Groq, Gemini, Mistral,
//! OpenRouter, Ollama, custom).

use std::collections::BTreeMap;

use serde_json::{json, Value};

use super::sse::SseEvent;
use super::{parse_args, Stop, StreamEvent, ToolCall, Turn, Wire};
use crate::assistant::tools::ToolDef;

#[derive(Default)]
struct Partial {
    id: String,
    name: String,
    args: String,
}

#[derive(Default)]
pub struct OpenAiWire {
    text: String,
    calls: BTreeMap<u64, Partial>,
    finish: Option<String>,
}

impl Wire for OpenAiWire {
    fn user(&self, text: &str) -> Value {
        json!({"role": "user", "content": text})
    }

    fn tool_results(&self, results: &[(String, String, bool)]) -> Vec<Value> {
        results
            .iter()
            .map(|(id, content, is_error)| {
                let content = if *is_error {
                    format!("Erreur : {content}")
                } else {
                    content.clone()
                };
                json!({"role": "tool", "tool_call_id": id, "content": content})
            })
            .collect()
    }

    fn request(&self, model: &str, system: &str, tools: &[ToolDef], history: &[Value]) -> Value {
        let mut messages = vec![json!({"role": "system", "content": system})];
        messages.extend(history.iter().cloned());
        let mut body = json!({"model": model, "messages": messages, "stream": true});
        if !tools.is_empty() {
            body["tools"] = tools
                .iter()
                .map(|t| {
                    json!({"type": "function", "function": {
                        "name": t.name, "description": t.description, "parameters": t.schema
                    }})
                })
                .collect();
        }
        body
    }

    fn parse(&mut self, event: &SseEvent) -> Vec<StreamEvent> {
        if event.data.trim() == "[DONE]" {
            return vec![];
        }
        let Ok(v) = serde_json::from_str::<Value>(&event.data) else {
            return vec![];
        };
        if let Some(err) = v.get("error") {
            let msg = err["message"]
                .as_str()
                .map(str::to_string)
                .unwrap_or_else(|| err.to_string());
            return vec![StreamEvent::Error(msg)];
        }
        let mut out = vec![];
        let Some(choice) = v["choices"].get(0) else {
            return out;
        };
        let delta = &choice["delta"];
        if let Some(t) = delta["content"].as_str().filter(|t| !t.is_empty()) {
            self.text.push_str(t);
            out.push(StreamEvent::Text(t.to_string()));
        }
        for (pos, tc) in delta["tool_calls"]
            .as_array()
            .into_iter()
            .flatten()
            .enumerate()
        {
            // Gemini may leave out `index`; fall back to the order in the chunk
            // after the calls already seen.
            let idx = tc["index"]
                .as_u64()
                .unwrap_or(self.calls.len() as u64 + pos as u64);
            let p = self.calls.entry(idx).or_default();
            if let Some(id) = tc["id"].as_str().filter(|s| !s.is_empty()) {
                p.id = id.to_string();
            }
            if let Some(n) = tc["function"]["name"].as_str() {
                p.name.push_str(n);
            }
            if let Some(a) = tc["function"]["arguments"].as_str() {
                p.args.push_str(a);
            } else if tc["function"]["arguments"].is_object() {
                p.args.push_str(&tc["function"]["arguments"].to_string());
            }
        }
        if let Some(f) = choice["finish_reason"].as_str() {
            self.finish = Some(f.to_string());
        }
        out
    }

    fn finish(self: Box<Self>) -> Turn {
        let mut calls = vec![];
        let mut wire_calls = vec![];
        for (i, (_, p)) in self.calls.into_iter().enumerate() {
            let id = if p.id.is_empty() {
                format!("call_{i}")
            } else {
                p.id
            };
            let (args, invalid) = parse_args(&p.args);
            wire_calls.push(json!({
                "id": id, "type": "function", "function": {"name": p.name, "arguments": p.args}
            }));
            calls.push(ToolCall {
                id,
                name: p.name,
                args,
                invalid,
            });
        }
        let mut assistant = json!({"role": "assistant"});
        assistant["content"] = if self.text.is_empty() && !wire_calls.is_empty() {
            Value::Null
        } else {
            Value::String(self.text)
        };
        if !wire_calls.is_empty() {
            assistant["tool_calls"] = Value::Array(wire_calls);
        }
        let stop = match self.finish.as_deref() {
            Some("length") => Stop::MaxTokens,
            Some("content_filter") => Stop::Refusal,
            _ if !calls.is_empty() => Stop::ToolUse,
            _ => Stop::End,
        };
        Turn {
            assistant,
            calls,
            stop,
        }
    }
}
