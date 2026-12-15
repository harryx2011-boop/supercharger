//! Sessions and refresh discipline shared by both sign-ins (oauth manual section 4): one refresh
//! per provider at a time, sign out only on 400/401/403 from the token endpoint, never on 429; a
//! network error or a 5xx keeps the session. Error text names the status and the issuer's reason,
//! never a token.

use super::vault;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::path::PathBuf;
use std::sync::{Mutex, OnceLock};
use std::time::Duration;

/// Refresh this long before the stated expiry.
const SKEW_MS: u64 = 60_000;

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Session {
    pub access_token: String,
    pub refresh_token: String,
    /// Milliseconds since 1970; 0 when the issuer stated no lifetime.
    pub expires_at: u64,
    pub email: Option<String>,
    pub plan: Option<String>,
    pub account_id: Option<String>,
}

/// The one vault blob per provider.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Stored {
    pub session: Option<Session>,
    pub api_key: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Cred {
    Bearer(String),
    Key(String),
}

/// Last-seen plan use from response headers; kept in memory only (an old number misleads).
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Usage {
    pub five_hour_pct: Option<f64>,
    pub week_pct: Option<f64>,
    pub observed_t: u64,
}

static USAGE: Mutex<Vec<(&'static str, Usage)>> = Mutex::new(Vec::new());

pub fn record_usage(name: &'static str, u: Option<Usage>) {
    let mut all = USAGE.lock().unwrap_or_else(|p| p.into_inner());
    all.retain(|(n, _)| *n != name);
    all.extend(u.map(|u| (name, u)));
}

pub fn last_usage(name: &str) -> Option<Usage> {
    USAGE.lock().unwrap_or_else(|p| p.into_inner()).iter().find(|(n, _)| *n == name).map(|(_, u)| *u)
}

pub fn now_ms() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64)
}

/// One client for every AI request. It never follows a redirect (manual section 8.5).
pub fn http() -> &'static reqwest::Client {
    static CLIENT: OnceLock<reqwest::Client> = OnceLock::new();
    CLIENT.get_or_init(|| reqwest::Client::builder().redirect(reqwest::redirect::Policy::none()).connect_timeout(Duration::from_secs(15)).build().expect("http client"))
}

/// The issuer's own words for a failure, never the request or a token.
pub fn reason(v: &Value) -> String {
    [&v["error_description"], &v["error"]["message"], &v["error"], &v["detail"], &v["message"]].into_iter().find_map(|x| x.as_str()).unwrap_or("no reason given").to_string()
}

pub enum Body {
    Json(Value),
    Form(String),
}

/// POSTs to a token endpoint. `Err((0, …))` is a network failure.
pub async fn post_token(url: &str, body: Body) -> Result<Value, (u16, String)> {
    let req = http().post(url).timeout(Duration::from_secs(15));
    let req = match body {
        Body::Json(v) => req.json(&v),
        Body::Form(f) => req.header(reqwest::header::CONTENT_TYPE, "application/x-www-form-urlencoded").body(f),
    };
    let res = req.send().await.map_err(|e| (0, e.without_url().to_string()))?;
    let status = res.status().as_u16();
    let v: Value = res.json().await.unwrap_or(Value::Null);
    if (200..300).contains(&status) && v["access_token"].is_string() { Ok(v) } else { Err((status, reason(&v))) }
}

pub struct Auth {
    /// Vault file name: "claude" or "chatgpt".
    pub name: &'static str,
    pub label: &'static str,
    pub dir: PathBuf,
    pub token_url: String,
    pub client_id: &'static str,
    /// Turns a token reply into the next session (claims, email, expiry).
    pub apply: fn(&Value, &Session) -> Result<Session, String>,
    /// Single flight: one refresh per provider per process.
    pub lock: &'static tokio::sync::Mutex<()>,
}

impl Auth {
    pub fn stored(&self) -> Stored {
        vault::load(&self.dir, self.name).unwrap_or_default()
    }

    pub fn save(&self, s: &Stored) -> Result<(), String> {
        if s.session.is_none() && s.api_key.is_none() {
            vault::remove(&self.dir, self.name);
            return Ok(());
        }
        vault::save(&self.dir, self.name, s)
    }

    /// The session, refreshed when it is near expiry, or when `stale` (a token that just got a
    /// 401) is still the stored one. A caller that waited on another's refresh gets its result.
    pub async fn fresh(&self, stale: Option<&str>) -> Result<Session, String> {
        let _one = self.lock.lock().await;
        let mut stored = self.stored();
        let s = stored.session.clone().ok_or_else(|| format!("You are not signed in to {}.", self.label))?;
        let due = match stale {
            Some(t) => t == s.access_token,
            None => s.expires_at != 0 && s.expires_at < now_ms() + SKEW_MS,
        };
        if !due {
            return Ok(s);
        }
        let body = json!({ "grant_type": "refresh_token", "refresh_token": s.refresh_token, "client_id": self.client_id });
        let label = self.label;
        match post_token(&self.token_url, Body::Json(body)).await {
            Ok(reply) => {
                let next = (self.apply)(&reply, &s)?;
                stored.session = Some(next.clone());
                self.save(&stored)?;
                Ok(next)
            }
            Err((status @ (400 | 401 | 403), why)) => {
                stored.session = None;
                self.save(&stored)?;
                record_usage(self.name, None);
                Err(format!("Your {label} sign-in has ended (the sign-in server answered HTTP {status}: {why}). Sign in again, or add an API key."))
            }
            Err((0, why)) => Err(format!("Could not reach the {label} sign-in server ({why}). You are still signed in; try again in a minute.")),
            Err((status, why)) => Err(format!("The {label} sign-in server answered HTTP {status} ({why}). You are still signed in; try again in a minute.")),
        }
    }

    /// The live credential: a usable signed-in session beats a stored key (manual section 2).
    pub async fn cred(&self, usable: fn(&Session) -> bool) -> Result<Cred, String> {
        let stored = self.stored();
        match (&stored.session, &stored.api_key) {
            (Some(s), _) if usable(s) => Ok(Cred::Bearer(self.fresh(None).await?.access_token)),
            (_, Some(k)) => Ok(Cred::Key(k.clone())),
            _ => Err(format!("Sign in with {} or add an API key first.", self.label)),
        }
    }
}

#[cfg(test)]
#[path = "tests/session.rs"]
mod tests;
