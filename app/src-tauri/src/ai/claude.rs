//! Claude: Pro/Max subscription sign-in and the Messages API transport (AI plan 11c).
//!
//! Borrowed client: the sign-in uses Claude Code's public OAuth client id, so Anthropic can
//! restrict or rotate it at any time. The failure then names the HTTP status and points at the
//! API key, which always works. Constants re-read from the installed Claude Code CLI on
//! 2026-11-08 (oauth manual section 9). A subscription request must carry the CLI identity line
//! as its whole first system block; a key request never claims to be Claude Code.

use super::agent::{Call, Model, ToolOut};
use super::loopback::{bind, open_browser, pkce, random_b64, wait_code, WINDOW};
use super::session::{http, now_ms, post_token, reason, record_usage, Auth, Body, Cred, Session, Usage};
use super::sse::Sse;
use super::vault;
use futures_util::StreamExt;
use serde_json::{json, Value};
use supercharge_core::tools::ToolSpec;

pub const CLIENT_ID: &str = "9d1c250a-e61b-44d9-88ed-5944d1962f5e";
pub const AUTHORIZE_URL: &str = "https://claude.com/cai/oauth/authorize";
pub const TOKEN_URL: &str = "https://platform.claude.com/v1/oauth/token";
const SCOPES: &str = "org:create_api_key user:profile user:inference user:sessions:claude_code user:mcp_servers user:file_upload user:plugins";
pub const IDENTITY: &str = "You are Claude Code, Anthropic's official CLI for Claude.";
const API: &str = "https://api.anthropic.com";
const OAUTH_BETA: &str = "oauth-2025-04-20";
const VERSION: &str = "2023-06-01";
const MAX_TOKENS: u32 = 32_000;
/// When the model catalog cannot be read.
const FALLBACK: &[(&str, &str)] = &[("claude-opus-5-5", "Claude Opus 5.5"), ("claude-sonnet-5-5", "Claude Sonnet 5.5"), ("claude-haiku-5-5", "Claude Haiku 5.5")];

static LOCK: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

pub fn auth() -> Auth {
    Auth { name: "claude", label: "Claude", dir: vault::dir(), token_url: TOKEN_URL.into(), client_id: CLIENT_ID, apply, lock: &LOCK }
}

fn redirect(port: u16) -> String {
    format!("http://localhost:{port}/callback")
}

pub fn authorize_url(port: u16, challenge: &str, state: &str) -> String {
    let q = [("code", "true"), ("client_id", CLIENT_ID), ("response_type", "code"), ("redirect_uri", &redirect(port)), ("scope", SCOPES), ("code_challenge", challenge), ("code_challenge_method", "S256"), ("state", state)];
    reqwest::Url::parse_with_params(AUTHORIZE_URL, q).expect("fixed url").into()
}

/// The redirect can deliver `code#state`; the code is the part before the hash.
pub fn exchange_body(code: &str, state: &str, verifier: &str, redirect: &str) -> Value {
    let code = code.split('#').next().unwrap_or(code);
    json!({ "grant_type": "authorization_code", "code": code, "state": state, "redirect_uri": redirect, "client_id": CLIENT_ID, "code_verifier": verifier })
}

/// A token reply (sign-in or refresh) on top of the previous session.
pub fn apply(body: &Value, prev: &Session) -> Result<Session, String> {
    let access = body["access_token"].as_str().ok_or("the sign-in server sent no access token")?;
    Ok(Session {
        access_token: access.into(),
        refresh_token: body["refresh_token"].as_str().map_or_else(|| prev.refresh_token.clone(), Into::into),
        expires_at: body["expires_in"].as_u64().map_or(0, |s| now_ms() + s * 1000),
        email: body["account"]["email_address"].as_str().map(Into::into).or_else(|| prev.email.clone()),
        plan: prev.plan.clone(),
        account_id: None,
    })
}

fn blocked(status: u16, why: &str) -> String {
    let what = if status == 0 { format!("could not reach the sign-in server: {why}") } else { format!("HTTP {status}: {why}") };
    format!("Claude sign-in failed ({what}). It borrows Claude Code's sign-in, which Anthropic can restrict at any time; an API key always works.")
}

fn with(req: reqwest::RequestBuilder, cred: &Cred) -> reqwest::RequestBuilder {
    match cred {
        Cred::Bearer(t) => req.bearer_auth(t).header("anthropic-beta", OAUTH_BETA),
        Cred::Key(k) => req.header("x-api-key", k),
    }
    .header("anthropic-version", VERSION)
}

/// "max" or "pro" from the profile, when it says.
async fn plan(token: &str) -> Option<String> {
    let res = with(http().get(format!("{API}/api/oauth/profile")), &Cred::Bearer(token.into())).send().await.ok()?;
    let v: Value = res.json().await.ok()?;
    let a = &v["account"];
    [("has_claude_max", "max"), ("has_claude_pro", "pro")].into_iter().find(|(k, _)| a[*k] == true).map(|(_, p)| p.to_string())
}

pub async fn sign_in(a: &Auth) -> Result<Session, String> {
    let p = pkce();
    let state = random_b64(32);
    let listener = bind(&[0]).await.map_err(|e| format!("Could not start the sign-in listener: {e}"))?;
    let port = listener.local_addr().map_err(|e| e.to_string())?.port();
    open_browser(&authorize_url(port, &p.challenge, &state))?;
    let code = wait_code(listener, "/callback", state.clone(), WINDOW).await?;
    let reply = post_token(&a.token_url, Body::Json(exchange_body(&code, &state, &p.verifier, &redirect(port)))).await.map_err(|(s, why)| blocked(s, &why))?;
    let mut s = apply(&reply, &Session::default())?;
    s.plan = plan(&s.access_token).await;
    let mut stored = a.stored();
    stored.session = Some(s.clone());
    a.save(&stored)?;
    Ok(s)
}

pub fn models_from(v: &Value) -> Vec<(String, String)> {
    let live: Vec<(String, String)> = v["data"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|m| {
            let id = m["id"].as_str()?;
            (id.starts_with("claude-") && !id.starts_with("claude-3")).then(|| (id.to_string(), m["display_name"].as_str().unwrap_or(id).to_string()))
        })
        .collect();
    if live.is_empty() { FALLBACK.iter().map(|(i, l)| (i.to_string(), l.to_string())).collect() } else { live }
}

async fn catalog(cred: &Cred) -> Result<Value, (u16, Value)> {
    let res = with(http().get(format!("{API}/v1/models?limit=100")), cred).send().await.map_err(|_| (0, Value::Null))?;
    let status = res.status().as_u16();
    let v: Value = res.json().await.unwrap_or(Value::Null);
    if (200..300).contains(&status) { Ok(v) } else { Err((status, v)) }
}

pub async fn models(cred: &Cred) -> Vec<(String, String)> {
    models_from(&catalog(cred).await.unwrap_or(Value::Null))
}

pub async fn check_key(key: &str) -> Result<(), String> {
    match catalog(&Cred::Key(key.into())).await {
        Ok(_) => Ok(()),
        Err((0, _)) => Err("Could not reach Claude to check that key. Try again when you are online.".into()),
        Err((s, v)) => Err(format!("Claude did not accept that key (HTTP {s}: {}).", reason(&v))),
    }
}

/// Plan use from the unified rate-limit headers (fractions of the window).
pub fn usage(h: &reqwest::header::HeaderMap) -> Option<Usage> {
    let pct = |n: &str| h.get(n)?.to_str().ok()?.parse::<f64>().ok().map(|v| v * 100.0);
    let (five, week) = (pct("anthropic-ratelimit-unified-5h-utilization"), pct("anthropic-ratelimit-unified-7d-utilization"));
    (five.is_some() || week.is_some()).then(|| Usage { five_hour_pct: five, week_pct: week, observed_t: now_ms() / 1000 })
}

pub fn system(subscription: bool, role: &str) -> Value {
    let mut blocks = vec![json!({ "type": "text", "text": role })];
    if subscription {
        blocks.insert(0, json!({ "type": "text", "text": IDENTITY }));
    }
    Value::Array(blocks)
}

pub fn user_msg(text: &str) -> Value {
    json!({ "role": "user", "content": [{ "type": "text", "text": text }] })
}

pub fn results_msg(results: &[ToolOut]) -> Value {
    let content: Vec<Value> = results.iter().map(|r| json!({ "type": "tool_result", "tool_use_id": r.id, "content": r.content, "is_error": r.is_error })).collect();
    json!({ "role": "user", "content": content })
}

pub fn request_body(model: &str, system: Value, tools: &[ToolSpec], messages: &[Value]) -> Value {
    let mut b = json!({ "model": model, "max_tokens": MAX_TOKENS, "stream": true, "system": system, "messages": messages, "cache_control": { "type": "ephemeral" } });
    if !tools.is_empty() {
        let schema = |t: &ToolSpec| serde_json::from_str::<Value>(t.input_schema).unwrap_or_else(|_| json!({ "type": "object" }));
        b["tools"] = tools.iter().map(|t| json!({ "name": t.name, "description": t.description, "input_schema": schema(t) })).collect();
    }
    b
}

fn append(b: &mut Value, key: &str, s: &str) {
    let joined = format!("{}{s}", b[key].as_str().unwrap_or(""));
    b[key] = Value::String(joined);
}

/// Rebuilds the assistant's content blocks from the stream, thinking signatures included, so
/// the turn replays exactly.
#[derive(Default)]
pub struct Assembly {
    pub blocks: Vec<Value>,
    json: Vec<String>,
    pub stop: Option<String>,
    pub error: Option<String>,
}

impl Assembly {
    pub fn feed(&mut self, event: &str, data: &str, text: &(dyn Fn(&str) + Sync)) {
        let Ok(v) = serde_json::from_str::<Value>(data) else { return };
        let i = v["index"].as_u64().unwrap_or(0) as usize;
        if event.starts_with("content_block") && self.blocks.len() <= i {
            self.blocks.resize(i + 1, Value::Null);
            self.json.resize(i + 1, String::new());
        }
        match event {
            "content_block_start" => self.blocks[i] = v["content_block"].clone(),
            "content_block_delta" => {
                let d = &v["delta"];
                let s = |k: &str| d[k].as_str().unwrap_or("");
                match d["type"].as_str().unwrap_or("") {
                    "text_delta" => {
                        append(&mut self.blocks[i], "text", s("text"));
                        text(s("text"));
                    }
                    "input_json_delta" => self.json[i].push_str(s("partial_json")),
                    "thinking_delta" => append(&mut self.blocks[i], "thinking", s("thinking")),
                    "signature_delta" => append(&mut self.blocks[i], "signature", s("signature")),
                    _ => {}
                }
            }
            "content_block_stop" if self.blocks[i]["type"] == "tool_use" && !self.json[i].is_empty() => {
                self.blocks[i]["input"] = serde_json::from_str(&self.json[i]).unwrap_or_else(|_| json!({}));
            }
            "message_delta" => self.stop = v["delta"]["stop_reason"].as_str().map(Into::into).or(self.stop.take()),
            "error" => self.error = Some(reason(&v)),
            _ => {}
        }
    }

    pub fn calls(&self) -> Vec<Call> {
        self.blocks
            .iter()
            .filter(|b| b["type"] == "tool_use")
            .map(|b| Call { id: b["id"].as_str().unwrap_or("").into(), name: b["name"].as_str().unwrap_or("").into(), args: b["input"].clone() })
            .collect()
    }
}

pub struct Chat {
    pub auth: Auth,
    pub model: String,
}

fn net(e: reqwest::Error) -> String {
    format!("Could not reach Claude ({}).", e.without_url())
}

impl Model for Chat {
    fn push_user(&self, h: &mut Vec<Value>, text: &str) {
        h.push(user_msg(text));
    }

    fn push_results(&self, h: &mut Vec<Value>, results: &[ToolOut]) {
        h.push(results_msg(results));
    }

    async fn step(&self, role: &str, tools: &'static [ToolSpec], h: &mut Vec<Value>, text: &(dyn Fn(&str) + Sync)) -> Result<Vec<Call>, String> {
        let mut cred = self.auth.cred(|_| true).await?;
        let mut retried = false;
        let res = loop {
            let sub = matches!(cred, Cred::Bearer(_));
            let body = request_body(&self.model, system(sub, role), tools, h);
            let res = with(http().post(format!("{API}/v1/messages")), &cred).json(&body).send().await.map_err(net)?;
            match (&cred, res.status().as_u16()) {
                // A token revoked before its expiry looks like this; refresh once and retry.
                (Cred::Bearer(t), 401) if !retried => {
                    cred = Cred::Bearer(self.auth.fresh(Some(t)).await?.access_token);
                    retried = true;
                }
                _ => break res,
            }
        };
        if matches!(cred, Cred::Bearer(_)) {
            record_usage("claude", usage(res.headers()));
        }
        let status = res.status().as_u16();
        if !(200..300).contains(&status) {
            let v: Value = res.json().await.unwrap_or(Value::Null);
            return Err(format!("Claude answered HTTP {status}: {}", reason(&v)));
        }
        let (mut a, mut sse, mut stream) = (Assembly::default(), Sse::default(), res.bytes_stream());
        while let Some(chunk) = stream.next().await {
            for (e, d) in sse.push(&chunk.map_err(net)?) {
                a.feed(&e, &d, text);
            }
        }
        if let Some(e) = a.error {
            return Err(format!("Claude stopped: {e}"));
        }
        if a.stop.as_deref() == Some("refusal") {
            return Err("Claude declined to answer that.".into());
        }
        if !a.blocks.is_empty() {
            h.push(json!({ "role": "assistant", "content": a.blocks.clone() }));
        }
        Ok(a.calls())
    }
}

#[cfg(test)]
#[path = "tests/claude.rs"]
mod tests;
