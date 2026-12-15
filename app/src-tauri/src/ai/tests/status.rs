use super::*;
use crate::ai::session::{Session, Stored, Usage};
use serde_json::Value;

fn keys(v: &Value, out: &mut Vec<String>) {
    if let Some(o) = v.as_object() {
        for (k, x) in o {
            out.push(k.clone());
            keys(x, out);
        }
    } else if let Some(a) = v.as_array() {
        a.iter().for_each(|x| keys(x, out));
    }
}

fn secret_session(plan: &str) -> Session {
    Session { access_token: "at-SECRET".into(), refresh_token: "rt-SECRET".into(), expires_at: 1, email: Some("h@example.com".into()), plan: Some(plan.into()), account_id: Some("acct-SECRET".into()) }
}

#[test]
fn a5_ai_status_carries_no_token_field() {
    let stored = Stored { session: Some(secret_session("max")), api_key: Some("sk-ant-SECRET".into()) };
    let usage = Usage { five_hour_pct: Some(40.0), week_pct: None, observed_t: 5 };
    let v = entry("claude", &stored, true, Some(&usage));
    assert!(!v.to_string().contains("SECRET"), "{v}");
    let mut k = Vec::new();
    keys(&v, &mut k);
    for key in &k {
        let l = key.to_ascii_lowercase();
        assert!(!l.contains("token") && !l.contains("key") && !l.contains("account") && !l.contains("secret"), "status names {key}");
    }
    assert_eq!((v["id"].as_str(), v["signedIn"].as_bool(), v["email"].as_str(), v["plan"].as_str(), v["via"].as_str()), (Some("claude"), Some(true), Some("h@example.com"), Some("max"), Some("subscription")));
    assert_eq!(v["usage"]["fiveHourPct"], 40.0);
}

#[test]
fn via_says_which_credential_is_live() {
    let key_only = Stored { session: None, api_key: Some("sk-SECRET".into()) };
    let v = entry("chatgpt", &key_only, false, None);
    assert_eq!((v["signedIn"].as_bool(), v["via"].as_str()), (Some(true), Some("api_key")));
    let none = entry("chatgpt", &Stored::default(), false, None);
    assert_eq!((none["signedIn"].as_bool(), none["via"].clone()), (Some(false), Value::Null));
    let free = Stored { session: Some(secret_session("free")), api_key: None };
    let f = entry("chatgpt", &free, false, None);
    assert_eq!((f["signedIn"].as_bool(), f["plan"].as_str(), f["via"].as_str()), (Some(true), Some("free"), Some("subscription")), "a free plan shows as signed in; sending says why it cannot answer");
    let free_with_key = Stored { session: Some(secret_session("free")), api_key: Some("sk-SECRET".into()) };
    assert_eq!(entry("chatgpt", &free_with_key, false, None)["via"], "api_key");
}
