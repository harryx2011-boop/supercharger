//! The built-in AI chat (AI plan 11c-11e, plan 2026-11-09-v0.3): Claude or ChatGPT, signed in
//! with the subscription or an API key, running Supercharger's own tools within Harry's per-area
//! levels, and only when he asks in the chat panel. A command says who is signed in, never a
//! token: tokens stay in the vault and this process.

pub(crate) mod agent;
mod chatgpt;
mod claude;
mod host;
mod loopback;
mod session;
mod signin;
mod sse;
#[cfg(test)]
mod testutil;
mod tools_app;
mod vault;

use serde_json::{json, Value};
use session::{last_usage, record_usage, Auth, Stored, Usage};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use supercharge_core::tools::TOOLS;
use tauri::AppHandle;

const PROVIDERS: [&str; 2] = ["claude", "chatgpt"];

type Conv = (String, Arc<Mutex<Vec<Value>>>);

/// Conversation id -> (provider, provider-native history). In memory only.
static CONVS: Mutex<Option<HashMap<String, Conv>>> = Mutex::new(None);
static SIGN_INS: signin::SignIns = signin::SignIns::new();

fn auth(provider: &str) -> Result<Auth, String> {
    match provider {
        "claude" => Ok(claude::auth()),
        "chatgpt" => Ok(chatgpt::auth()),
        _ => Err(format!("unknown provider {provider}")),
    }
}

fn new_id() -> String {
    let mut b = [0u8; 8];
    getrandom::fill(&mut b).expect("system random");
    b.iter().map(|x| format!("{x:02x}")).collect()
}

/// One provider's row in `ai_status`. `routes`: the session can carry traffic (a free ChatGPT
/// plan signs in but cannot).
fn entry(id: &str, s: &Stored, routes: bool, usage: Option<&Usage>) -> Value {
    let session = s.session.as_ref();
    let via = match (session, &s.api_key) {
        (Some(_), _) if routes => Some("subscription"),
        (_, Some(_)) => Some("api_key"),
        (Some(_), None) => Some("subscription"),
        _ => None,
    };
    let mut v = json!({ "id": id, "signedIn": via.is_some(), "via": via });
    if let Some(e) = session.and_then(|x| x.email.as_ref()) {
        v["email"] = json!(e);
    }
    if let Some(p) = session.and_then(|x| x.plan.as_ref()) {
        v["plan"] = json!(p);
    }
    if let Some(u) = usage {
        v["usage"] = json!(u);
    }
    v
}

fn ok(r: Result<(), String>) -> Value {
    match r {
        Ok(()) => json!({ "ok": true }),
        Err(m) => json!({ "ok": false, "message": m }),
    }
}

#[tauri::command]
pub async fn ai_status() -> Result<Value, String> {
    let rows: Vec<Value> = PROVIDERS
        .iter()
        .map(|&id| {
            let s = auth(id).expect("known provider").stored();
            let routes = id == "claude" || s.session.as_ref().is_some_and(|x| chatgpt::entitled(x.plan.as_deref()));
            entry(id, &s, routes, last_usage(id).as_ref())
        })
        .collect();
    Ok(json!({ "providers": rows }))
}

#[tauri::command]
pub async fn ai_sign_in(provider: String) -> Result<Value, String> {
    let a = auth(&provider)?;
    let i = usize::from(provider == "chatgpt");
    let sign_in = async {
        let r = if provider == "claude" { claude::sign_in(&a).await } else { chatgpt::sign_in(&a).await };
        r.map(|_| ())
    };
    Ok(ok(SIGN_INS.run(i, sign_in).await))
}

/// Stops the browser sign-in that is waiting for this provider; `{ ok: true }` either way.
#[tauri::command]
pub async fn ai_sign_in_cancel(provider: String) -> Result<Value, String> {
    auth(&provider)?;
    SIGN_INS.cancel(usize::from(provider == "chatgpt")).await;
    Ok(json!({ "ok": true }))
}

/// Forgets this provider: the session and the API key.
#[tauri::command]
pub async fn ai_sign_out(provider: String) -> Result<Value, String> {
    let a = auth(&provider)?;
    a.save(&Stored::default())?;
    record_usage(a.name, None);
    Ok(json!({ "ok": true }))
}

/// Checks the key with one cheap call, then stores it; an empty key removes it.
#[tauri::command]
pub async fn ai_set_key(provider: String, key: String) -> Result<Value, String> {
    let a = auth(&provider)?;
    let key = key.trim().to_string();
    if !key.is_empty() {
        let checked = if provider == "claude" { claude::check_key(&key).await } else { chatgpt::check_key(&key).await };
        if checked.is_err() {
            return Ok(ok(checked));
        }
    }
    let mut s = a.stored();
    s.api_key = (!key.is_empty()).then_some(key);
    Ok(ok(a.save(&s)))
}

/// Newest first, as each catalog orders them; the static list when no catalog answers.
#[tauri::command]
pub async fn ai_models(provider: String) -> Result<Value, String> {
    let a = auth(&provider)?;
    let rows = if provider == "claude" {
        match a.cred(|_| true).await {
            Ok(c) => claude::models(&c).await,
            Err(_) => claude::models_from(&Value::Null),
        }
    } else {
        match chatgpt::cred(&a).await {
            Ok(c) => chatgpt::models(&a, &c).await,
            Err(_) => chatgpt::models_from(&Value::Null),
        }
    };
    Ok(rows.into_iter().map(|(id, label)| json!({ "id": id, "label": label })).collect())
}

fn conversation(id: Option<String>, provider: &str) -> (String, Arc<Mutex<Vec<Value>>>) {
    let mut g = CONVS.lock().unwrap_or_else(|p| p.into_inner());
    let all = g.get_or_insert_with(HashMap::new);
    if let Some((id, conv)) = id.and_then(|id| all.get(&id).filter(|(p, _)| p == provider).map(|(_, c)| (id, c.clone()))) {
        return (id, conv);
    }
    let id = new_id();
    let conv = Arc::new(Mutex::new(Vec::new()));
    all.insert(id.clone(), (provider.to_string(), conv.clone()));
    (id, conv)
}

#[tauri::command]
pub async fn ai_send(app: AppHandle, provider: String, model: String, conversation_id: Option<String>, text: String) -> Result<Value, String> {
    let a = auth(&provider)?;
    let text = text.trim().to_string();
    if text.is_empty() {
        return Err("Type a question first.".into());
    }
    let (conversation_id, conv) = conversation(conversation_id, &provider);
    let job_id = new_id();
    let h = host::AppHost { app: app.clone(), job_id: job_id.clone() };
    host::start(app, job_id.clone(), async move {
        if provider == "claude" {
            agent::run(&claude::Chat { auth: a, model }, &h, TOOLS, &conv, &text).await
        } else {
            agent::run(&chatgpt::Chat { auth: a, model }, &h, TOOLS, &conv, &text).await
        }
    });
    Ok(json!({ "jobId": job_id, "conversationId": conversation_id }))
}

#[tauri::command]
pub async fn ai_stop(app: AppHandle, job_id: String) -> Result<Value, String> {
    Ok(json!({ "ok": host::stop(&app, &job_id) }))
}

#[tauri::command]
pub async fn ai_tool_answer(job_id: String, call_id: String, allow: bool) -> Result<Value, String> {
    Ok(json!({ "ok": host::answer(&job_id, &call_id, allow) }))
}

#[cfg(test)]
#[path = "tests/status.rs"]
mod status_tests;
