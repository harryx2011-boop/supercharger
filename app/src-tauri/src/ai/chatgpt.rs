//! ChatGPT: Plus/Pro subscription sign-in and the Codex Responses transport (AI plan 11d), and
//! the OpenAI API-key path on the public Responses API.
//!
//! Borrowed client: the sign-in uses the Codex CLI's public OAuth client id, so OpenAI can
//! restrict or rotate it at any time; the failure names the HTTP status and points at the API
//! key. The redirect is fixed to port 1455, then 1457, as the CLI does. A free plan signs in but
//! every model fails, so only a paid plan routes traffic. The catalog was re-read from the Codex
//! CLI's own cache on 2026-11-08: model ids no longer all carry "codex", so the list is the
//! catalog's `visibility: "list"` rows by priority.

use super::agent::{Call, Model, ToolOut};
use super::loopback::{bind, open_browser, pkce, random_b64, wait_code, WINDOW};
use super::session::{http, now_ms, post_token, reason, record_usage, Auth, Body, Cred, Session, Usage};
use super::sse::Sse;
use super::vault;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine;
use futures_util::StreamExt;
use reqwest::header::{ACCEPT, USER_AGENT};
use serde_json::{json, Value};
use supercharge_core::tools::ToolSpec;

pub const CLIENT_ID: &str = "app_EMoamEEZ73f0CkXaXp7hrann";
pub const AUTHORIZE_URL: &str = "https://auth.openai.com/oauth/authorize";
pub const TOKEN_URL: &str = "https://auth.openai.com/oauth/token";
const SCOPES: &str = "openid profile email offline_access api.connectors.read api.connectors.invoke";
const PORTS: [u16; 2] = [1455, 1457];
const CODEX: &str = "https://chatgpt.com/backend-api/codex";
const CLIENT_VERSION: &str = "0.166.0";
const UA: &str = "codex_cli_rs/0.166.0 (Windows x86_64) Supercharger";
const OPENAI: &str = "https://api.openai.com/v1";
const AUTH_CLAIM: &str = "https://api.openai.com/auth";
/// When a catalog cannot be read: the listed rows of the Codex CLI's cache, and API chat models.
const FALLBACK: &[(&str, &str)] = &[("gpt-6-luna", "GPT-6-Luna"), ("gpt-5.6-terra", "GPT-5.6-Terra"), ("gpt-5.6-luna", "GPT-5.6-Luna")];
const KEY_FALLBACK: &[(&str, &str)] = &[("gpt-5.1", "gpt-5.1"), ("gpt-5", "gpt-5")];
const NOT_CHAT: &[&str] = &["audio", "realtime", "transcribe", "tts", "image", "search", "embedding", "instruct"];

static LOCK: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

pub fn auth() -> Auth {
    Auth { name: "chatgpt", label: "ChatGPT", dir: vault::dir(), token_url: TOKEN_URL.into(), client_id: CLIENT_ID, apply, lock: &LOCK }
}

fn redirect(port: u16) -> String {
    format!("http://localhost:{port}/auth/callback")
}

pub fn authorize_url(port: u16, challenge: &str, state: &str) -> String {
    let q = [
        ("response_type", "code"), ("client_id", CLIENT_ID), ("redirect_uri", &redirect(port)), ("scope", SCOPES), ("code_challenge", challenge), ("code_challenge_method", "S256"),
        ("id_token_add_organizations", "true"), ("codex_cli_simplified_flow", "true"), ("state", state), ("originator", "codex_cli_rs"),
    ];
    reqwest::Url::parse_with_params(AUTHORIZE_URL, q).expect("fixed url").into()
}

fn form(pairs: &[(&str, &str)]) -> String {
    let mut u = reqwest::Url::parse("http://x/").expect("fixed url");
    u.query_pairs_mut().extend_pairs(pairs);
    u.query().unwrap_or("").to_string()
}

pub fn exchange_form(code: &str, verifier: &str, redirect: &str) -> String {
    form(&[("grant_type", "authorization_code"), ("code", code), ("redirect_uri", redirect), ("client_id", CLIENT_ID), ("code_verifier", verifier)])
}

/// A JWT's payload; our own tokens' claims are read, not verified.
fn claims(jwt: &str) -> Value {
    jwt.split('.').nth(1).and_then(|p| URL_SAFE_NO_PAD.decode(p.trim_end_matches('=')).ok()).and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or(Value::Null)
}

pub fn apply(body: &Value, prev: &Session) -> Result<Session, String> {
    let access = body["access_token"].as_str().ok_or("the sign-in server sent no access token")?;
    let (id, at) = (body["id_token"].as_str().map_or(Value::Null, claims), claims(access));
    let auth = |k: &str| id[AUTH_CLAIM][k].as_str().or(at[AUTH_CLAIM][k].as_str()).map(String::from);
    let account_id = auth("chatgpt_account_id").or_else(|| prev.account_id.clone()).ok_or("This ChatGPT sign-in has no account id, so it cannot make requests. Sign in again.")?;
    Ok(Session {
        access_token: access.into(),
        refresh_token: body["refresh_token"].as_str().map_or_else(|| prev.refresh_token.clone(), Into::into),
        expires_at: at["exp"].as_u64().map(|e| e * 1000).or_else(|| body["expires_in"].as_u64().map(|s| now_ms() + s * 1000)).unwrap_or(0),
        email: id["email"].as_str().or(id["https://api.openai.com/profile"]["email"].as_str()).map(Into::into).or_else(|| prev.email.clone()),
        plan: auth("chatgpt_plan_type").or_else(|| prev.plan.clone()),
        account_id: Some(account_id),
    })
}

/// Matched by exclusion, so a new paid tier is never locked out; no plan means the backend decides.
pub fn entitled(plan: Option<&str>) -> bool {
    !matches!(plan, Some("free" | "unknown"))
}

fn usable(s: &Session) -> bool {
    entitled(s.plan.as_deref()) && s.account_id.is_some()
}

pub async fn bind_ports() -> Result<tokio::net::TcpListener, String> {
    bind(&PORTS).await.map_err(|_| "Ports 1455 and 1457 are both in use, so ChatGPT sign-in cannot start. Please close the Codex CLI (its sign-in uses the same ports) and try again.".to_string())
}

pub async fn sign_in(a: &Auth) -> Result<Session, String> {
    let p = pkce();
    let state = random_b64(16);
    let listener = bind_ports().await?;
    let port = listener.local_addr().map_err(|e| e.to_string())?.port();
    open_browser(&authorize_url(port, &p.challenge, &state))?;
    let code = wait_code(listener, "/auth/callback", state, WINDOW).await?;
    let reply = post_token(&a.token_url, Body::Form(exchange_form(&code, &p.verifier, &redirect(port)))).await.map_err(|(s, why)| {
        let what = if s == 0 { format!("could not reach the sign-in server: {why}") } else { format!("HTTP {s}: {why}") };
        format!("ChatGPT sign-in failed ({what}). It borrows the Codex CLI's sign-in, which OpenAI can restrict at any time; an API key always works.")
    })?;
    let s = apply(&reply, &Session::default())?;
    let mut stored = a.stored();
    stored.session = Some(s.clone());
    a.save(&stored)?;
    Ok(s)
}

/// The live credential, with a plain reason when a free plan is the only one.
pub async fn cred(a: &Auth) -> Result<Cred, String> {
    let st = a.stored();
    match (&st.session, &st.api_key) {
        (Some(s), None) if !usable(s) => Err(format!("Your ChatGPT plan ({}) does not include the models Supercharger uses. Use a Plus or Pro plan, or add an OpenAI API key.", s.plan.as_deref().unwrap_or("unknown"))),
        _ => a.cred(usable).await,
    }
}

fn request(a: &Auth, cred: &Cred, path: &str, post: bool) -> reqwest::RequestBuilder {
    match cred {
        Cred::Bearer(t) => {
            let account = a.stored().session.and_then(|s| s.account_id).unwrap_or_default();
            let url = format!("{CODEX}/{path}");
            (if post { http().post(url) } else { http().get(url) }).bearer_auth(t).header("chatgpt-account-id", account).header("originator", "codex_cli_rs").header(USER_AGENT, UA)
        }
        Cred::Key(k) => {
            let url = format!("{OPENAI}/{}", path.split('?').next().unwrap_or(path));
            (if post { http().post(url) } else { http().get(url) }).bearer_auth(k)
        }
    }
}

pub fn models_from(v: &Value) -> Vec<(String, String)> {
    let mut rows: Vec<&Value> = v["models"].as_array().into_iter().flatten().filter(|m| m["visibility"] == "list" && m["slug"].is_string()).collect();
    rows.sort_by_key(|m| m["priority"].as_i64().unwrap_or(i64::MAX));
    let live: Vec<(String, String)> = rows.iter().map(|m| (m["slug"].as_str().unwrap_or("").into(), m["display_name"].as_str().or(m["slug"].as_str()).unwrap_or("").into())).collect();
    if live.is_empty() { FALLBACK.iter().map(|(i, l)| (i.to_string(), l.to_string())).collect() } else { live }
}

fn dated(id: &str) -> bool {
    id.len() > 11 && id[id.len() - 10..].char_indices().all(|(i, c)| if i == 4 || i == 7 { c == '-' } else { c.is_ascii_digit() })
}

pub fn key_models_from(v: &Value) -> Vec<(String, String)> {
    let mut rows: Vec<(&str, i64)> = v["data"].as_array().into_iter().flatten().filter_map(|m| Some((m["id"].as_str()?, m["created"].as_i64().unwrap_or(0)))).filter(|(id, _)| id.starts_with("gpt-") && !dated(id) && !NOT_CHAT.iter().any(|n| id.contains(n))).collect();
    rows.sort_by_key(|(_, c)| -c);
    let live: Vec<(String, String)> = rows.into_iter().map(|(id, _)| (id.to_string(), id.to_string())).collect();
    if live.is_empty() { KEY_FALLBACK.iter().map(|(i, l)| (i.to_string(), l.to_string())).collect() } else { live }
}

pub async fn models(a: &Auth, cred: &Cred) -> Vec<(String, String)> {
    let v = match request(a, cred, &format!("models?client_version={CLIENT_VERSION}"), false).send().await {
        Ok(r) if r.status().is_success() => r.json().await.unwrap_or(Value::Null),
        _ => Value::Null,
    };
    if matches!(cred, Cred::Bearer(_)) { models_from(&v) } else { key_models_from(&v) }
}

pub async fn check_key(key: &str) -> Result<(), String> {
    match http().get(format!("{OPENAI}/models")).bearer_auth(key).send().await {
        Ok(r) if r.status().is_success() => Ok(()),
        Ok(r) => {
            let s = r.status().as_u16();
            Err(format!("OpenAI did not accept that key (HTTP {s}: {}).", reason(&r.json().await.unwrap_or(Value::Null))))
        }
        Err(_) => Err("Could not reach OpenAI to check that key. Try again when you are online.".into()),
    }
}

/// Plan use as the Codex backend reports it (percent of the short and the weekly window).
fn usage(h: &reqwest::header::HeaderMap) -> Option<Usage> {
    let pct = |n: &str| h.get(n)?.to_str().ok()?.parse::<f64>().ok();
    let (five, week) = (pct("x-codex-primary-used-percent"), pct("x-codex-secondary-used-percent"));
    (five.is_some() || week.is_some()).then(|| Usage { five_hour_pct: five, week_pct: week, observed_t: now_ms() / 1000 })
}

pub fn user_item(text: &str) -> Value {
    json!({ "type": "message", "role": "user", "content": [{ "type": "input_text", "text": text }] })
}

pub fn result_items(results: &[ToolOut]) -> Vec<Value> {
    results.iter().map(|r| json!({ "type": "function_call_output", "call_id": r.id, "output": r.content })).collect()
}

pub fn request_body(model: &str, instructions: &str, tools: &[ToolSpec], input: &[Value]) -> Value {
    let schema = |t: &ToolSpec| serde_json::from_str::<Value>(t.input_schema).unwrap_or_else(|_| json!({ "type": "object" }));
    let tools: Vec<Value> = tools.iter().map(|t| json!({ "type": "function", "name": t.name, "description": t.description, "parameters": schema(t), "strict": false })).collect();
    json!({ "model": model, "instructions": instructions, "input": input, "tools": tools, "tool_choice": "auto", "parallel_tool_calls": false, "store": false, "stream": true, "include": [] })
}

#[derive(Default)]
pub struct Assembly {
    pub text: String,
    pub calls: Vec<Call>,
    pub done: bool,
    pub error: Option<String>,
}

impl Assembly {
    pub fn feed(&mut self, data: &str, text: &(dyn Fn(&str) + Sync)) {
        let Ok(v) = serde_json::from_str::<Value>(data) else { return };
        let it = &v["item"];
        match v["type"].as_str().unwrap_or("") {
            "response.output_text.delta" => {
                let d = v["delta"].as_str().unwrap_or("");
                self.text.push_str(d);
                text(d);
            }
            "response.output_item.done" if it["type"] == "function_call" => {
                let args = it["arguments"].as_str().and_then(|s| serde_json::from_str(s).ok()).unwrap_or_else(|| json!({}));
                self.calls.push(Call { id: it["call_id"].as_str().unwrap_or("").into(), name: it["name"].as_str().unwrap_or("").into(), args });
            }
            "response.completed" | "response.incomplete" => self.done = true,
            "response.failed" => self.error = Some(reason(&v["response"])),
            "error" => self.error = Some(reason(&v)),
            _ => {}
        }
    }

    /// The turn as replayable input: text, then each call by `call_id` only (a server `fc_` id
    /// would make the backend ask for reasoning items this transcript does not keep).
    pub fn items(&self) -> Vec<Value> {
        let text = (!self.text.is_empty()).then(|| json!({ "type": "message", "role": "assistant", "content": [{ "type": "output_text", "text": self.text }] }));
        text.into_iter().chain(self.calls.iter().map(|c| json!({ "type": "function_call", "call_id": c.id, "name": c.name, "arguments": c.args.to_string() }))).collect()
    }
}

pub struct Chat {
    pub auth: Auth,
    pub model: String,
}

fn net(e: reqwest::Error) -> String {
    format!("Could not reach ChatGPT ({}).", e.without_url())
}

impl Model for Chat {
    fn push_user(&self, h: &mut Vec<Value>, text: &str) {
        h.push(user_item(text));
    }

    fn push_results(&self, h: &mut Vec<Value>, results: &[ToolOut]) {
        h.extend(result_items(results));
    }

    async fn step(&self, role: &str, tools: &'static [ToolSpec], h: &mut Vec<Value>, text: &(dyn Fn(&str) + Sync)) -> Result<Vec<Call>, String> {
        let mut cred = cred(&self.auth).await?;
        let mut retried = false;
        let res = loop {
            let body = request_body(&self.model, role, tools, h);
            let res = request(&self.auth, &cred, "responses", true).header(ACCEPT, "text/event-stream").json(&body).send().await.map_err(net)?;
            match (&cred, res.status().as_u16()) {
                (Cred::Bearer(t), 401) if !retried => {
                    cred = Cred::Bearer(self.auth.fresh(Some(t)).await?.access_token);
                    retried = true;
                }
                _ => break res,
            }
        };
        if matches!(cred, Cred::Bearer(_)) {
            record_usage("chatgpt", usage(res.headers()));
        }
        let status = res.status().as_u16();
        if !(200..300).contains(&status) {
            let v: Value = res.json().await.unwrap_or(Value::Null);
            return Err(format!("ChatGPT answered HTTP {status}: {}", reason(&v)));
        }
        let (mut a, mut sse, mut stream) = (Assembly::default(), Sse::default(), res.bytes_stream());
        while let Some(chunk) = stream.next().await {
            for (_, d) in sse.push(&chunk.map_err(net)?) {
                a.feed(&d, text);
            }
        }
        if let Some(e) = a.error {
            return Err(format!("ChatGPT stopped: {e}"));
        }
        if !a.done {
            return Err("ChatGPT's reply broke off before it finished. Ask again.".into());
        }
        h.extend(a.items());
        Ok(a.calls)
    }
}

#[cfg(test)]
#[path = "tests/chatgpt.rs"]
mod tests;
