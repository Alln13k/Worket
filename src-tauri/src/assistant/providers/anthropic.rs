//! Anthropic Messages API. Assistant content blocks (thinking included) are
//! rebuilt from the stream and sent back unchanged on the next request.

use std::collections::BTreeMap;

use serde_json::{json, Value};

use super::sse::SseEvent;
use super::{parse_args, Stop, StreamEvent, ToolCall, Turn, Wire};
use crate::assistant::tools::ToolDef;

const MAX_TOKENS: u32 = 16_000;

#[derive(Default)]
pub struct AnthropicWire {
    blocks: BTreeMap<u64, Value>,
    /// Tool input JSON as it arrives, per block index.
    partial: BTreeMap<u64, String>,
    stop: Option<String>,
}

fn push_str(block: &mut Value, field: &str, piece: &str) {
    let cur = block[field].as_str().unwrap_or("").to_string();
    block[field] = Value::String(cur + piece);
}

impl Wire for AnthropicWire {
    fn user(&self, text: &str) -> Value {
        json!({"role": "user", "content": text})
    }

    fn tool_results(&self, results: &[(String, String, bool)]) -> Vec<Value> {
        let blocks: Vec<Value> = results
            .iter()
            .map(|(id, content, is_error)| {
                let mut b = json!({"type": "tool_result", "tool_use_id": id, "content": content});
                if *is_error {
                    b["is_error"] = Value::Bool(true);
                }
                b
            })
            .collect();
        vec![json!({"role": "user", "content": blocks})]
    }

    fn request(&self, model: &str, system: &str, tools: &[ToolDef], history: &[Value]) -> Value {
        let mut body = json!({
            "model": model,
            "max_tokens": MAX_TOKENS,
            "system": system,
            "messages": history,
            "stream": true,
        });
        if !tools.is_empty() {
            body["tools"] = tools
                .iter()
                .map(|t| {
                    json!({
                        "name": t.name,
                        "description": t.description,
                        "input_schema": t.schema,
                        "eager_input_streaming": true,
                    })
                })
                .collect();
        }
        body
    }

    fn parse(&mut self, event: &SseEvent) -> Vec<StreamEvent> {
        let Ok(v) = serde_json::from_str::<Value>(&event.data) else {
            return vec![];
        };
        let idx = v["index"].as_u64().unwrap_or(0);
        match v["type"].as_str().unwrap_or("") {
            "content_block_start" => {
                self.blocks.insert(idx, v["content_block"].clone());
                if let Some(t) = v["content_block"]["text"]
                    .as_str()
                    .filter(|t| !t.is_empty())
                {
                    return vec![StreamEvent::Text(t.to_string())];
                }
            }
            "content_block_delta" => {
                let d = &v["delta"];
                let Some(block) = self.blocks.get_mut(&idx) else {
                    return vec![];
                };
                match d["type"].as_str().unwrap_or("") {
                    "text_delta" => {
                        let t = d["text"].as_str().unwrap_or("");
                        push_str(block, "text", t);
                        return vec![StreamEvent::Text(t.to_string())];
                    }
                    "thinking_delta" => {
                        push_str(block, "thinking", d["thinking"].as_str().unwrap_or(""))
                    }
                    "signature_delta" => {
                        push_str(block, "signature", d["signature"].as_str().unwrap_or(""))
                    }
                    "input_json_delta" => self
                        .partial
                        .entry(idx)
                        .or_default()
                        .push_str(d["partial_json"].as_str().unwrap_or("")),
                    _ => {}
                }
            }
            "message_delta" => {
                if let Some(s) = v["delta"]["stop_reason"].as_str() {
                    self.stop = Some(s.to_string());
                }
            }
            "error" => {
                let msg = v["error"]["message"]
                    .as_str()
                    .unwrap_or("Erreur du fournisseur");
                return vec![StreamEvent::Error(msg.to_string())];
            }
            _ => {}
        }
        vec![]
    }

    fn finish(self: Box<Self>) -> Turn {
        let mut content = vec![];
        let mut calls = vec![];
        let mut partial = self.partial;
        for (idx, mut block) in self.blocks {
            match block["type"].as_str() {
                // The API refuses empty text blocks on the way back.
                Some("text") if block["text"].as_str().unwrap_or("").is_empty() => continue,
                Some("tool_use") => {
                    let raw = partial.remove(&idx).unwrap_or_default();
                    let (args, invalid) = if raw.is_empty() {
                        (block["input"].clone(), None)
                    } else {
                        parse_args(&raw)
                    };
                    block["input"] = args.clone();
                    calls.push(ToolCall {
                        id: block["id"].as_str().unwrap_or("").to_string(),
                        name: block["name"].as_str().unwrap_or("").to_string(),
                        args,
                        invalid,
                    });
                }
                _ => {}
            }
            content.push(block);
        }
        let stop = match self.stop.as_deref() {
            Some("max_tokens") | Some("model_context_window_exceeded") => Stop::MaxTokens,
            Some("refusal") => Stop::Refusal,
            _ if !calls.is_empty() => Stop::ToolUse,
            _ => Stop::End,
        };
        Turn {
            assistant: json!({"role": "assistant", "content": content}),
            calls,
            stop,
        }
    }
}
