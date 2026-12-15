use super::*;
use crate::ai::agent::ToolOut;
use serde_json::json;
use std::sync::Mutex;
use supercharge_core::tools::{Area, Host, Level, ToolSpec};

static TOOL: &[ToolSpec] = &[ToolSpec { name: "storage_scan", description: "Map a drive.", area: Area::Storage, level: Level::Watch, expert: false, host: Host::App, input_schema: r#"{"type":"object","properties":{"root":{"type":"string"}}}"# }];

#[test]
fn the_authorize_url_carries_the_cli_parameters_and_s256() {
    let u = reqwest::Url::parse(&authorize_url(64841, "CHAL", "STATE")).unwrap();
    let q: std::collections::HashMap<_, _> = u.query_pairs().into_owned().collect();
    assert_eq!(u.as_str().split('?').next().unwrap(), AUTHORIZE_URL);
    assert_eq!(q["client_id"], CLIENT_ID);
    assert_eq!(q["code"], "true");
    assert_eq!(q["response_type"], "code");
    assert_eq!(q["redirect_uri"], "http://localhost:64841/callback");
    assert_eq!(q["code_challenge"], "CHAL");
    assert_eq!(q["code_challenge_method"], "S256");
    assert_eq!(q["state"], "STATE");
    assert!(q["scope"].contains("user:inference") && q["scope"].contains("user:profile"));
}

#[test]
fn the_exchange_is_json_with_state_and_the_code_before_the_hash() {
    let b = exchange_body("the-code#the-state", "the-state", "VER", "http://localhost:1/callback");
    assert_eq!(b, json!({ "grant_type": "authorization_code", "code": "the-code", "state": "the-state", "redirect_uri": "http://localhost:1/callback", "client_id": CLIENT_ID, "code_verifier": "VER" }));
}

#[test]
fn a_token_reply_becomes_a_session_with_the_account_email() {
    let s = apply(&json!({ "access_token": "at", "refresh_token": "rt", "expires_in": 3600, "account": { "email_address": "h@example.com" } }), &Session::default()).unwrap();
    assert_eq!((s.access_token.as_str(), s.refresh_token.as_str(), s.email.as_deref()), ("at", "rt", Some("h@example.com")));
    assert!(s.expires_at > now_ms() + 3_500_000);
    let refreshed = apply(&json!({ "access_token": "at2" }), &s).unwrap();
    assert_eq!((refreshed.refresh_token.as_str(), refreshed.email.as_deref()), ("rt", Some("h@example.com")), "a refresh without a new refresh token keeps the old one");
    assert!(apply(&json!({}), &s).is_err());
}

#[test]
fn a_subscription_request_starts_with_the_identity_block_whole() {
    let sub = system(true, "ROLE");
    assert_eq!(sub[0], json!({ "type": "text", "text": IDENTITY }));
    assert_eq!(sub[1]["text"], "ROLE");
    let key = system(false, "ROLE");
    assert_eq!(key.as_array().unwrap().len(), 1, "an API key request does not claim to be Claude Code");
    let body = request_body("claude-opus-5-5", sub, TOOL, &[user_msg("hi")]);
    assert_eq!(body["stream"], true);
    assert_eq!(body["tools"][0]["name"], "storage_scan");
    assert_eq!(body["tools"][0]["input_schema"]["properties"]["root"]["type"], "string");
    assert_eq!(body["messages"][0], json!({ "role": "user", "content": [{ "type": "text", "text": "hi" }] }));
    assert!(body.get("thinking").is_none() && body.get("temperature").is_none());
}

#[test]
fn a_stream_assembles_thinking_text_and_tool_use_blocks() {
    let seen = Mutex::new(String::new());
    let mut a = Assembly::default();
    let events = [
        ("message_start", r#"{"type":"message_start","message":{"id":"m"}}"#),
        ("content_block_start", r#"{"index":0,"content_block":{"type":"thinking","thinking":"","signature":""}}"#),
        ("content_block_delta", r#"{"index":0,"delta":{"type":"signature_delta","signature":"SIG"}}"#),
        ("content_block_stop", r#"{"index":0}"#),
        ("content_block_start", r#"{"index":1,"content_block":{"type":"text","text":""}}"#),
        ("content_block_delta", r#"{"index":1,"delta":{"type":"text_delta","text":"Let me "}}"#),
        ("content_block_delta", r#"{"index":1,"delta":{"type":"text_delta","text":"look."}}"#),
        ("content_block_start", r#"{"index":2,"content_block":{"type":"tool_use","id":"tu_1","name":"storage_scan","input":{}}}"#),
        ("content_block_delta", r#"{"index":2,"delta":{"type":"input_json_delta","partial_json":"{\"root\":"}}"#),
        ("content_block_delta", r#"{"index":2,"delta":{"type":"input_json_delta","partial_json":"\"C:\\\\\"}"}}"#),
        ("content_block_stop", r#"{"index":2}"#),
        ("message_delta", r#"{"delta":{"stop_reason":"tool_use"}}"#),
        ("message_stop", "{}"),
    ];
    for (e, d) in events {
        a.feed(e, d, &|t: &str| seen.lock().unwrap().push_str(t));
    }
    assert_eq!(seen.into_inner().unwrap(), "Let me look.");
    assert_eq!(a.stop.as_deref(), Some("tool_use"));
    assert_eq!(a.blocks[0], json!({ "type": "thinking", "thinking": "", "signature": "SIG" }));
    assert_eq!(a.blocks[2], json!({ "type": "tool_use", "id": "tu_1", "name": "storage_scan", "input": { "root": "C:\\" } }));
    let calls = a.calls();
    assert_eq!((calls[0].id.as_str(), calls[0].name.as_str()), ("tu_1", "storage_scan"));
    assert_eq!(calls[0].args, json!({ "root": "C:\\" }));
}

#[test]
fn an_error_event_is_reported() {
    let mut a = Assembly::default();
    a.feed("error", r#"{"type":"error","error":{"type":"overloaded_error","message":"Overloaded"}}"#, &|_| {});
    assert_eq!(a.error.as_deref(), Some("Overloaded"));
}

#[test]
fn tool_results_go_back_as_one_user_message() {
    let m = results_msg(&[ToolOut { id: "tu_1".into(), content: "<tool_data>x</tool_data>".into(), is_error: false }, ToolOut { id: "tu_2".into(), content: "no".into(), is_error: true }]);
    assert_eq!(m["role"], "user");
    assert_eq!(m["content"][0], json!({ "type": "tool_result", "tool_use_id": "tu_1", "content": "<tool_data>x</tool_data>", "is_error": false }));
    assert_eq!(m["content"][1]["is_error"], true);
}

#[test]
fn the_model_list_keeps_current_claude_models_in_api_order() {
    let m = models_from(&json!({ "data": [{ "id": "claude-opus-5-5", "display_name": "Claude Opus 5.5" }, { "id": "claude-3-haiku-20240307", "display_name": "Claude Haiku 3" }, { "id": "claude-sonnet-5-5", "display_name": "Claude Sonnet 5.5" }] }));
    assert_eq!(m, vec![("claude-opus-5-5".to_string(), "Claude Opus 5.5".to_string()), ("claude-sonnet-5-5".into(), "Claude Sonnet 5.5".into())]);
    assert_eq!(models_from(&json!({}))[0].0, "claude-opus-5-5", "no catalog falls back to the static list");
}

#[test]
fn plan_usage_comes_from_the_unified_rate_limit_headers() {
    let mut h = reqwest::header::HeaderMap::new();
    h.insert("anthropic-ratelimit-unified-5h-utilization", "0.42".parse().unwrap());
    h.insert("anthropic-ratelimit-unified-7d-utilization", "0.1".parse().unwrap());
    let u = usage(&h).unwrap();
    assert_eq!((u.five_hour_pct, u.week_pct), (Some(42.0), Some(10.0)));
    assert!(usage(&reqwest::header::HeaderMap::new()).is_none());
}
