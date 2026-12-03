use serde_json::{json, Value};

use super::sse::{Parser, SseEvent};
use super::*;
use crate::assistant::tools::{self, Scope};

fn run(kind: ProviderKind, raw: &str) -> (Vec<StreamEvent>, Turn) {
    let mut parser = Parser::default();
    let mut wire = wire(kind);
    let mut events = vec![];
    // Feed in awkward 7-byte chunks to exercise split lines and split UTF-8.
    for chunk in raw.as_bytes().chunks(7) {
        for ev in parser.feed(chunk) {
            events.extend(wire.parse(&ev));
        }
    }
    for ev in parser.finish() {
        events.extend(wire.parse(&ev));
    }
    (events, wire.finish())
}

fn text_of(events: &[StreamEvent]) -> String {
    events
        .iter()
        .filter_map(|e| match e {
            StreamEvent::Text(t) => Some(t.as_str()),
            _ => None,
        })
        .collect()
}

#[test]
fn sse_parser_handles_crlf_comments_multiline_data_and_flush() {
    let mut p = Parser::default();
    let mut out = p.feed(b": ping\r\nevent: a\r\ndata: 1\r\ndata: 2\r\n\r\ndata: [DONE]\n\n");
    out.extend(p.feed("data: é".as_bytes()));
    out.extend(p.finish());
    assert_eq!(
        out,
        vec![
            SseEvent {
                event: Some("a".into()),
                data: "1\n2".into()
            },
            SseEvent {
                event: None,
                data: "[DONE]".into()
            },
            SseEvent {
                event: None,
                data: "é".into()
            },
        ]
    );
}

const OPENAI_STREAM: &str = concat!(
    "data: {\"choices\":[{\"index\":0,\"delta\":{\"role\":\"assistant\",\"content\":\"Je regarde \"}}]}\n\n",
    "data: {\"choices\":[{\"index\":0,\"delta\":{\"content\":\"le fichier.\"}}]}\n\n",
    "data: {\"choices\":[{\"index\":0,\"delta\":{\"tool_calls\":[{\"index\":0,\"id\":\"call_1\",\"type\":\"function\",\"function\":{\"name\":\"read_file\",\"arguments\":\"\"}}]}}]}\n\n",
    "data: {\"choices\":[{\"index\":0,\"delta\":{\"tool_calls\":[{\"index\":0,\"function\":{\"arguments\":\"{\\\"pa\"}}]}}]}\n\n",
    "data: {\"choices\":[{\"index\":0,\"delta\":{\"tool_calls\":[{\"index\":0,\"function\":{\"arguments\":\"th\\\":\\\"README.md\\\"}\"}}]}}]}\n\n",
    "data: {\"choices\":[{\"index\":0,\"delta\":{\"tool_calls\":[{\"index\":1,\"id\":\"call_2\",\"type\":\"function\",\"function\":{\"name\":\"list_dir\",\"arguments\":\"{\\\"path\\\":\\\"\\\"}\"}}]}}]}\n\n",
    "data: {\"choices\":[{\"index\":0,\"delta\":{},\"finish_reason\":\"tool_calls\"}]}\n\n",
    "data: [DONE]\n\n",
);

#[test]
fn openai_stream_text_and_split_tool_arguments() {
    let (events, turn) = run(ProviderKind::OpenAi, OPENAI_STREAM);
    assert_eq!(text_of(&events), "Je regarde le fichier.");
    assert_eq!(turn.stop, Stop::ToolUse);
    assert_eq!(turn.calls.len(), 2);
    assert_eq!(turn.calls[0].id, "call_1");
    assert_eq!(turn.calls[0].name, "read_file");
    assert_eq!(turn.calls[0].args, json!({"path": "README.md"}));
    assert_eq!(turn.calls[0].invalid, None);
    assert_eq!(turn.calls[1].name, "list_dir");
    assert_eq!(
        turn.assistant,
        json!({
            "role": "assistant",
            "content": "Je regarde le fichier.",
            "tool_calls": [
                {"id": "call_1", "type": "function", "function": {"name": "read_file", "arguments": "{\"path\":\"README.md\"}"}},
                {"id": "call_2", "type": "function", "function": {"name": "list_dir", "arguments": "{\"path\":\"\"}"}}
            ]
        })
    );
}

#[test]
fn openai_text_only_and_invalid_arguments() {
    let raw = concat!(
        "data: {\"choices\":[{\"index\":0,\"delta\":{\"content\":\"Bonjour\"},\"finish_reason\":\"stop\"}]}\n\n",
        "data: [DONE]\n\n"
    );
    let (_, turn) = run(ProviderKind::Groq, raw);
    assert_eq!(turn.stop, Stop::End);
    assert!(turn.calls.is_empty());
    assert_eq!(
        turn.assistant,
        json!({"role": "assistant", "content": "Bonjour"})
    );

    // Some providers say "stop" even when they called a tool; the args may be broken.
    let raw = concat!(
        "data: {\"choices\":[{\"index\":0,\"delta\":{\"tool_calls\":[{\"index\":0,\"id\":\"c\",\"function\":{\"name\":\"read_file\",\"arguments\":\"{\\\"path\\\": \"}}]},\"finish_reason\":\"stop\"}]}\n\n",
    );
    let (_, turn) = run(ProviderKind::Gemini, raw);
    assert_eq!(turn.stop, Stop::ToolUse);
    assert_eq!(turn.calls[0].invalid.as_deref(), Some("{\"path\": "));
}

#[test]
fn openai_error_payload_and_length_stop() {
    let (events, _) = run(
        ProviderKind::OpenRouter,
        "data: {\"error\":{\"message\":\"Rate limit\"}}\n\n",
    );
    assert!(matches!(&events[..], [StreamEvent::Error(m)] if m.contains("Rate limit")));
    let (_, turn) = run(
        ProviderKind::Mistral,
        "data: {\"choices\":[{\"index\":0,\"delta\":{\"content\":\"…\"},\"finish_reason\":\"length\"}]}\n\n",
    );
    assert_eq!(turn.stop, Stop::MaxTokens);
}

const ANTHROPIC_STREAM: &str = concat!(
    "event: message_start\ndata: {\"type\":\"message_start\",\"message\":{\"id\":\"msg_1\",\"type\":\"message\",\"role\":\"assistant\",\"content\":[]}}\n\n",
    "event: ping\ndata: {\"type\":\"ping\"}\n\n",
    "event: content_block_start\ndata: {\"type\":\"content_block_start\",\"index\":0,\"content_block\":{\"type\":\"thinking\",\"thinking\":\"\",\"signature\":\"\"}}\n\n",
    "event: content_block_delta\ndata: {\"type\":\"content_block_delta\",\"index\":0,\"delta\":{\"type\":\"thinking_delta\",\"thinking\":\"Il faut lire \"}}\n\n",
    "event: content_block_delta\ndata: {\"type\":\"content_block_delta\",\"index\":0,\"delta\":{\"type\":\"thinking_delta\",\"thinking\":\"le README.\"}}\n\n",
    "event: content_block_delta\ndata: {\"type\":\"content_block_delta\",\"index\":0,\"delta\":{\"type\":\"signature_delta\",\"signature\":\"c2lnbmF0dXJl\"}}\n\n",
    "event: content_block_stop\ndata: {\"type\":\"content_block_stop\",\"index\":0}\n\n",
    "event: content_block_start\ndata: {\"type\":\"content_block_start\",\"index\":1,\"content_block\":{\"type\":\"text\",\"text\":\"\"}}\n\n",
    "event: content_block_delta\ndata: {\"type\":\"content_block_delta\",\"index\":1,\"delta\":{\"type\":\"text_delta\",\"text\":\"Je lis \"}}\n\n",
    "event: content_block_delta\ndata: {\"type\":\"content_block_delta\",\"index\":1,\"delta\":{\"type\":\"text_delta\",\"text\":\"le fichier.\"}}\n\n",
    "event: content_block_stop\ndata: {\"type\":\"content_block_stop\",\"index\":1}\n\n",
    "event: content_block_start\ndata: {\"type\":\"content_block_start\",\"index\":2,\"content_block\":{\"type\":\"tool_use\",\"id\":\"toolu_1\",\"name\":\"read_file\",\"input\":{}}}\n\n",
    "event: content_block_delta\ndata: {\"type\":\"content_block_delta\",\"index\":2,\"delta\":{\"type\":\"input_json_delta\",\"partial_json\":\"{\\\"path\\\": \\\"READ\"}}\n\n",
    "event: content_block_delta\ndata: {\"type\":\"content_block_delta\",\"index\":2,\"delta\":{\"type\":\"input_json_delta\",\"partial_json\":\"ME.md\\\"}\"}}\n\n",
    "event: content_block_stop\ndata: {\"type\":\"content_block_stop\",\"index\":2}\n\n",
    "event: message_delta\ndata: {\"type\":\"message_delta\",\"delta\":{\"stop_reason\":\"tool_use\",\"stop_sequence\":null},\"usage\":{\"output_tokens\":40}}\n\n",
    "event: message_stop\ndata: {\"type\":\"message_stop\"}\n\n",
);

#[test]
fn anthropic_stream_keeps_thinking_and_builds_tool_use() {
    let (events, turn) = run(ProviderKind::Anthropic, ANTHROPIC_STREAM);
    assert_eq!(text_of(&events), "Je lis le fichier.");
    assert_eq!(turn.stop, Stop::ToolUse);
    assert_eq!(turn.calls.len(), 1);
    assert_eq!(turn.calls[0].id, "toolu_1");
    assert_eq!(turn.calls[0].args, json!({"path": "README.md"}));
    assert_eq!(
        turn.assistant,
        json!({
            "role": "assistant",
            "content": [
                {"type": "thinking", "thinking": "Il faut lire le README.", "signature": "c2lnbmF0dXJl"},
                {"type": "text", "text": "Je lis le fichier."},
                {"type": "tool_use", "id": "toolu_1", "name": "read_file", "input": {"path": "README.md"}}
            ]
        })
    );
}

#[test]
fn anthropic_error_refusal_and_redacted_thinking() {
    let (events, _) = run(
        ProviderKind::Anthropic,
        "event: error\ndata: {\"type\":\"error\",\"error\":{\"type\":\"overloaded_error\",\"message\":\"Overloaded\"}}\n\n",
    );
    assert!(matches!(&events[..], [StreamEvent::Error(m)] if m.contains("Overloaded")));

    let raw = concat!(
        "event: content_block_start\ndata: {\"type\":\"content_block_start\",\"index\":0,\"content_block\":{\"type\":\"redacted_thinking\",\"data\":\"abc\"}}\n\n",
        "event: content_block_stop\ndata: {\"type\":\"content_block_stop\",\"index\":0}\n\n",
        "event: message_delta\ndata: {\"type\":\"message_delta\",\"delta\":{\"stop_reason\":\"refusal\"}}\n\n",
    );
    let (_, turn) = run(ProviderKind::Anthropic, raw);
    assert_eq!(turn.stop, Stop::Refusal);
    assert_eq!(
        turn.assistant["content"],
        json!([{"type": "redacted_thinking", "data": "abc"}])
    );
}

#[test]
fn anthropic_invalid_tool_json_is_flagged() {
    let raw = concat!(
        "event: content_block_start\ndata: {\"type\":\"content_block_start\",\"index\":0,\"content_block\":{\"type\":\"tool_use\",\"id\":\"t\",\"name\":\"read_file\",\"input\":{}}}\n\n",
        "event: content_block_delta\ndata: {\"type\":\"content_block_delta\",\"index\":0,\"delta\":{\"type\":\"input_json_delta\",\"partial_json\":\"{\\\"path\\\": \\\"a\"}}\n\n",
        "event: content_block_stop\ndata: {\"type\":\"content_block_stop\",\"index\":0}\n\n",
        "event: message_delta\ndata: {\"type\":\"message_delta\",\"delta\":{\"stop_reason\":\"max_tokens\"}}\n\n",
    );
    let (_, turn) = run(ProviderKind::Anthropic, raw);
    assert_eq!(turn.stop, Stop::MaxTokens);
    assert_eq!(turn.calls[0].invalid.as_deref(), Some("{\"path\": \"a"));
    assert_eq!(turn.assistant["content"][0]["input"], json!({}));
}

fn tool_defs() -> Vec<tools::ToolDef> {
    tools::definitions(&Scope {
        project_id: Some("p".into()),
    })
}

#[test]
fn request_bodies_have_the_right_shape() {
    let history = vec![wire(ProviderKind::OpenAi).user("Salut")];
    let body = wire(ProviderKind::OpenAi).request("gpt-x", "Tu es Worket.", &tool_defs(), &history);
    assert_eq!(body["model"], "gpt-x");
    assert_eq!(body["stream"], true);
    assert_eq!(
        body["messages"][0],
        json!({"role": "system", "content": "Tu es Worket."})
    );
    assert_eq!(
        body["messages"][1],
        json!({"role": "user", "content": "Salut"})
    );
    assert_eq!(body["tools"][0]["type"], "function");
    assert!(body["tools"][0]["function"]["parameters"]["properties"].is_object());

    let a = wire(ProviderKind::Anthropic);
    let body = a.request(
        "claude-opus-5-5",
        "Tu es Worket.",
        &tool_defs(),
        &[a.user("Salut")],
    );
    assert_eq!(body["model"], "claude-opus-5-5");
    assert_eq!(body["max_tokens"], 16000);
    assert_eq!(body["system"], "Tu es Worket.");
    assert_eq!(body["stream"], true);
    assert!(body.get("temperature").is_none());
    assert!(body.get("thinking").is_none());
    assert_eq!(
        body["messages"][0],
        json!({"role": "user", "content": "Salut"})
    );
    let t = &body["tools"][0];
    assert!(t["input_schema"]["properties"].is_object());
    assert_eq!(t["eager_input_streaming"], true);
    assert!(t.get("type").is_none());

    // No tools: no tools key at all (drafts).
    let body = a.request("m", "s", &[], &[a.user("x")]);
    assert!(body.get("tools").is_none());
    let body = wire(ProviderKind::Ollama).request("m", "s", &[], &[]);
    assert!(body.get("tools").is_none());
}

#[test]
fn tool_results_per_wire() {
    let results = vec![
        ("call_1".to_string(), "contenu".to_string(), false),
        (
            "call_2".to_string(),
            "Refusé par l'utilisateur".to_string(),
            true,
        ),
    ];
    let o = wire(ProviderKind::OpenAi).tool_results(&results);
    assert_eq!(
        o,
        vec![
            json!({"role": "tool", "tool_call_id": "call_1", "content": "contenu"}),
            json!({"role": "tool", "tool_call_id": "call_2", "content": "Erreur : Refusé par l'utilisateur"}),
        ]
    );
    let a = wire(ProviderKind::Anthropic).tool_results(&results);
    assert_eq!(
        a,
        vec![json!({"role": "user", "content": [
            {"type": "tool_result", "tool_use_id": "call_1", "content": "contenu"},
            {"type": "tool_result", "tool_use_id": "call_2", "content": "Refusé par l'utilisateur", "is_error": true}
        ]})]
    );
}

#[test]
fn presets_endpoints_and_headers() {
    let ids: Vec<&str> = PRESETS.iter().map(|p| p.kind.id()).collect();
    assert_eq!(ids, crate::settings::AI_PROVIDERS);
    assert_eq!(ProviderKind::parse("groq"), Some(ProviderKind::Groq));
    assert_eq!(ProviderKind::parse("nope"), None);

    assert_eq!(
        base_url(ProviderKind::Groq, None).unwrap(),
        "https://api.groq.com/openai/v1"
    );
    assert_eq!(
        base_url(ProviderKind::Ollama, Some("http://pc:11434/v1")).unwrap(),
        "http://pc:11434/v1"
    );
    assert!(base_url(ProviderKind::Custom, None).is_err());
    assert_eq!(
        chat_url(ProviderKind::OpenAi, "https://api.openai.com/v1"),
        "https://api.openai.com/v1/chat/completions"
    );
    assert_eq!(
        chat_url(ProviderKind::Anthropic, "https://api.anthropic.com/v1"),
        "https://api.anthropic.com/v1/messages"
    );

    let h = headers(ProviderKind::Anthropic, Some("sk-ant"));
    assert!(h.contains(&("x-api-key".to_string(), "sk-ant".to_string())));
    assert!(h.contains(&("anthropic-version".to_string(), "2026-10-21".to_string())));
    let h = headers(ProviderKind::OpenAi, Some("sk"));
    assert!(h.contains(&("authorization".to_string(), "Bearer sk".to_string())));
    assert!(headers(ProviderKind::Ollama, None)
        .iter()
        .all(|(k, _)| k != "authorization"));
    assert!(PRESETS
        .iter()
        .find(|p| p.kind == ProviderKind::Ollama)
        .map(|p| !p.needs_key)
        .unwrap());
}

#[test]
fn model_lists_are_parsed_and_filtered() {
    let v: Value = json!({"data": [
        {"id": "gpt-5"}, {"id": "text-embedding-3-small"}, {"id": "whisper-1"}, {"id": "gpt-5-mini"}
    ]});
    assert_eq!(parse_models(&v), vec!["gpt-5", "gpt-5-mini"]);
    let v: Value = json!({"data": [{"id": "models/gemini-pro"}]});
    assert_eq!(parse_models(&v), vec!["gemini-pro"]);
}
