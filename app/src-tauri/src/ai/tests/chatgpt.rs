use super::*;
use crate::ai::agent::ToolOut;
use base64::Engine;
use serde_json::{json, Value};
use std::sync::Mutex;
use supercharge_core::tools::{Area, Host, Level, ToolSpec};

static TOOL: &[ToolSpec] = &[ToolSpec { name: "health", description: "PC health.", area: Area::Diagnose, level: Level::Watch, expert: false, host: Host::App, input_schema: r#"{"type":"object","properties":{}}"# }];

fn jwt(claims: Value) -> String {
    let b = |v: &Value| base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(v.to_string());
    format!("{}.{}.sig", b(&json!({ "alg": "RS256" })), b(&claims))
}

fn token_reply(plan: &str, account: Option<&str>) -> Value {
    let auth = match account {
        Some(a) => json!({ "chatgpt_account_id": a, "chatgpt_plan_type": plan }),
        None => json!({ "chatgpt_plan_type": plan }),
    };
    json!({
        "access_token": jwt(json!({ "exp": 2_000_000_000u64, "https://api.openai.com/auth": auth })),
        "refresh_token": "rt",
        "id_token": jwt(json!({ "email": "h@example.com", "https://api.openai.com/auth": auth })),
    })
}

#[test]
fn the_authorize_url_matches_the_codex_cli() {
    let u = reqwest::Url::parse(&authorize_url(1455, "CHAL", "STATE")).unwrap();
    let q: std::collections::HashMap<_, _> = u.query_pairs().into_owned().collect();
    assert_eq!(u.as_str().split('?').next().unwrap(), AUTHORIZE_URL);
    assert_eq!(q["client_id"], CLIENT_ID);
    assert_eq!(q["redirect_uri"], "http://localhost:1455/auth/callback");
    assert_eq!(q["code_challenge_method"], "S256");
    assert_eq!(q["id_token_add_organizations"], "true");
    assert_eq!(q["codex_cli_simplified_flow"], "true");
    assert_eq!(q["originator"], "codex_cli_rs");
    assert!(q["scope"].contains("offline_access"));
}

#[test]
fn the_exchange_is_form_encoded() {
    let f = exchange_form("a b&c", "VER", "http://localhost:1455/auth/callback");
    assert_eq!(f, format!("grant_type=authorization_code&code=a+b%26c&redirect_uri=http%3A%2F%2Flocalhost%3A1455%2Fauth%2Fcallback&client_id={CLIENT_ID}&code_verifier=VER"));
}

#[test]
fn the_session_comes_from_the_jwt_claims() {
    let s = apply(&token_reply("plus", Some("acct-1")), &Session::default()).unwrap();
    assert_eq!(s.account_id.as_deref(), Some("acct-1"));
    assert_eq!(s.plan.as_deref(), Some("plus"));
    assert_eq!(s.email.as_deref(), Some("h@example.com"));
    assert_eq!(s.expires_at, 2_000_000_000_000);
    let err = apply(&token_reply("plus", None), &Session::default()).unwrap_err();
    assert!(err.contains("account"), "no account id means no session: {err}");
}

#[test]
fn a_free_plan_signs_in_but_does_not_route() {
    assert!(!entitled(Some("free")) && !entitled(Some("unknown")));
    assert!(entitled(Some("plus")) && entitled(Some("pro")) && entitled(Some("team")) && entitled(None));
}

#[test]
fn both_ports_taken_says_close_the_codex_cli() {
    tauri::async_runtime::block_on(async {
        let _a = std::net::TcpListener::bind(("127.0.0.1", 1455));
        let _b = std::net::TcpListener::bind(("127.0.0.1", 1457));
        let err = bind_ports().await.unwrap_err();
        assert!(err.contains("close the Codex CLI"), "{err}");
    });
}

#[test]
fn the_request_is_streamed_and_not_stored() {
    let b = request_body("gpt-6-luna", "ROLE", TOOL, &[user_item("hi")]);
    assert_eq!((b["stream"].clone(), b["store"].clone(), b["parallel_tool_calls"].clone()), (json!(true), json!(false), json!(false)));
    assert_eq!(b["instructions"], "ROLE");
    assert_eq!(b["tools"][0], json!({ "type": "function", "name": "health", "description": "PC health.", "parameters": { "type": "object", "properties": {} }, "strict": false }));
    assert_eq!(b["input"][0], json!({ "type": "message", "role": "user", "content": [{ "type": "input_text", "text": "hi" }] }));
}

#[test]
fn a_stream_gives_text_and_a_call_replayed_by_call_id_only() {
    let seen = Mutex::new(String::new());
    let mut a = Assembly::default();
    let events = [
        r#"{"type":"response.output_text.delta","delta":"Checking "}"#,
        r#"{"type":"response.output_text.delta","delta":"now."}"#,
        r#"{"type":"response.output_item.done","item":{"type":"reasoning","id":"rs_1"}}"#,
        r#"{"type":"response.output_item.done","item":{"type":"function_call","id":"fc_9","call_id":"call_1","name":"health","arguments":"{}"}}"#,
        r#"{"type":"response.completed","response":{"usage":{}}}"#,
    ];
    for d in events {
        a.feed(d, &|t: &str| seen.lock().unwrap().push_str(t));
    }
    assert_eq!(seen.into_inner().unwrap(), "Checking now.");
    assert!(a.done);
    assert_eq!((a.calls[0].id.as_str(), a.calls[0].name.as_str(), a.calls[0].args.clone()), ("call_1", "health", json!({})));
    let items = a.items();
    assert_eq!(items[0], json!({ "type": "message", "role": "assistant", "content": [{ "type": "output_text", "text": "Checking now." }] }));
    assert_eq!(items[1], json!({ "type": "function_call", "call_id": "call_1", "name": "health", "arguments": "{}" }));
    assert_eq!(result_items(&[ToolOut { id: "call_1".into(), content: "<tool_data>x</tool_data>".into(), is_error: false }])[0], json!({ "type": "function_call_output", "call_id": "call_1", "output": "<tool_data>x</tool_data>" }));
}

#[test]
fn a_failed_response_is_an_error() {
    let mut a = Assembly::default();
    a.feed(r#"{"type":"response.failed","response":{"error":{"message":"The 'x' model is not supported when using Codex with a ChatGPT account."}}}"#, &|_| {});
    assert!(a.error.unwrap().contains("not supported"));
}

#[test]
fn the_model_list_is_the_listed_catalog_by_priority() {
    let m = models_from(&json!({ "models": [
        { "slug": "gpt-5.6-terra", "display_name": "GPT-5.6-Terra", "visibility": "list", "priority": 8 },
        { "slug": "gpt-reserve", "display_name": "GPT-Reserve", "visibility": "hide", "priority": 4 },
        { "slug": "gpt-6-luna", "display_name": "GPT-6-Luna", "visibility": "list", "priority": 5 },
    ] }));
    assert_eq!(m, vec![("gpt-6-luna".to_string(), "GPT-6-Luna".to_string()), ("gpt-5.6-terra".into(), "GPT-5.6-Terra".into())]);
    assert!(!models_from(&json!({})).is_empty(), "no catalog falls back to the static list");
}

#[test]
fn api_key_models_are_the_chat_models_newest_first() {
    let m = key_models_from(&json!({ "data": [
        { "id": "gpt-5.1", "created": 10 }, { "id": "gpt-6", "created": 20 }, { "id": "text-embedding-3-large", "created": 30 },
        { "id": "gpt-6-realtime", "created": 25 }, { "id": "gpt-6-audio", "created": 26 }, { "id": "dall-e-3", "created": 5 },
    ] }));
    assert_eq!(m.iter().map(|(id, _)| id.as_str()).collect::<Vec<_>>(), vec!["gpt-6", "gpt-5.1"]);
}
