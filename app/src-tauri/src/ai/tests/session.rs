use super::*;
use crate::ai::testutil::{serve, temp_dir};
use serde_json::Value;
use std::path::PathBuf;

static LOCK: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

fn plain(body: &Value, prev: &Session) -> Result<Session, String> {
    Ok(Session {
        access_token: body["access_token"].as_str().ok_or("no access_token")?.into(),
        refresh_token: body["refresh_token"].as_str().unwrap_or(&prev.refresh_token).into(),
        expires_at: now_ms() + 3_600_000,
        ..prev.clone()
    })
}

fn auth(dir: PathBuf, token_url: String) -> Auth {
    Auth { name: "claude", label: "Claude", dir, token_url, client_id: "client-1", apply: plain, lock: &LOCK }
}

fn stale() -> Session {
    Session { access_token: "at-old".into(), refresh_token: "rt-old".into(), expires_at: now_ms() - 1, email: Some("h@example.com".into()), plan: Some("max".into()), account_id: None }
}

fn signed_in(tag: &str, url: String) -> Auth {
    let a = auth(temp_dir(tag), url);
    a.save(&Stored { session: Some(stale()), api_key: None }).unwrap();
    a
}

#[test]
fn a2_a_429_on_refresh_keeps_the_session() {
    let (url, rx) = serve(vec![(429, r#"{"error":"rate_limit_error"}"#.into())]);
    let a = signed_in("a2-429", url);
    let err = tauri::async_runtime::block_on(a.fresh(None)).unwrap_err();
    assert!(err.contains("429") && err.contains("still signed in"), "{err}");
    assert_eq!(a.stored().session.unwrap().refresh_token, "rt-old");
    let req = rx.recv().unwrap();
    assert!(req.contains(r#""grant_type":"refresh_token""#) && req.contains(r#""refresh_token":"rt-old""#) && req.contains(r#""client_id":"client-1""#), "{req}");
}

#[test]
fn a2_a_400_401_or_403_on_refresh_signs_out() {
    for status in [400, 401, 403] {
        let (url, _rx) = serve(vec![(status, r#"{"error":"invalid_grant","error_description":"Refresh token revoked"}"#.into())]);
        let a = signed_in("a2-out", url);
        a.save(&Stored { session: Some(stale()), api_key: Some("sk-kept".into()) }).unwrap();
        let err = tauri::async_runtime::block_on(a.fresh(None)).unwrap_err();
        assert!(err.contains(&status.to_string()) && err.contains("Refresh token revoked") && err.contains("Sign in again"), "{err}");
        let after = a.stored();
        assert!(after.session.is_none(), "HTTP {status} must sign out");
        assert_eq!(after.api_key.as_deref(), Some("sk-kept"), "signing out a session keeps the API key path");
    }
}

#[test]
fn a2_a_server_error_or_no_network_keeps_the_session() {
    let (url, _rx) = serve(vec![(503, "{}".into())]);
    let a = signed_in("a2-503", url);
    assert!(tauri::async_runtime::block_on(a.fresh(None)).is_err());
    assert!(a.stored().session.is_some());
    let gone = signed_in("a2-net", "http://127.0.0.1:9".into());
    assert!(tauri::async_runtime::block_on(gone.fresh(None)).is_err());
    assert!(gone.stored().session.is_some());
}

#[test]
fn a_refresh_stores_the_rotated_tokens() {
    let (url, _rx) = serve(vec![(200, r#"{"access_token":"at-new","refresh_token":"rt-new","expires_in":3600}"#.into())]);
    let a = signed_in("rotate", url);
    let s = tauri::async_runtime::block_on(a.fresh(None)).unwrap();
    assert_eq!((s.access_token.as_str(), s.refresh_token.as_str()), ("at-new", "rt-new"));
    assert_eq!(a.stored().session.unwrap().access_token, "at-new");
}

#[test]
fn a_live_token_is_not_refreshed_and_a_forced_one_is_shared() {
    let (url, rx) = serve(vec![]);
    let a = auth(temp_dir("live"), url);
    let live = Session { expires_at: now_ms() + 3_600_000, ..stale() };
    a.save(&Stored { session: Some(live.clone()), api_key: None }).unwrap();
    assert_eq!(tauri::async_runtime::block_on(a.fresh(None)).unwrap().access_token, "at-old");
    // A caller holding an older token after a 401: someone already rotated it, so no new request.
    assert_eq!(tauri::async_runtime::block_on(a.fresh(Some("at-older"))).unwrap().access_token, "at-old");
    let unknown_life = Session { expires_at: 0, ..stale() };
    a.save(&Stored { session: Some(unknown_life), api_key: None }).unwrap();
    assert!(tauri::async_runtime::block_on(a.fresh(None)).is_ok(), "no stated lifetime means no refresh on every call");
    assert!(rx.try_recv().is_err(), "no request reached the token endpoint");
}

#[test]
fn the_credential_prefers_the_session_then_the_key() {
    let a = auth(temp_dir("cred"), "http://127.0.0.1:9".into());
    assert!(tauri::async_runtime::block_on(a.cred(|_| true)).is_err());
    a.save(&Stored { session: None, api_key: Some("sk-1".into()) }).unwrap();
    assert_eq!(tauri::async_runtime::block_on(a.cred(|_| true)).unwrap(), Cred::Key("sk-1".into()));
    let live = Session { expires_at: now_ms() + 3_600_000, ..stale() };
    a.save(&Stored { session: Some(live), api_key: Some("sk-1".into()) }).unwrap();
    assert_eq!(tauri::async_runtime::block_on(a.cred(|_| true)).unwrap(), Cred::Bearer("at-old".into()));
    assert_eq!(tauri::async_runtime::block_on(a.cred(|_| false)).unwrap(), Cred::Key("sk-1".into()), "an unusable session falls back to the key");
}
