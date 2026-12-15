//! Auto profiles (plan 2026-11-09-v0.3, goal 12). Reads and Undo go to the service pipe; edits go
//! through the elevated `profile-set` (one UAC prompt), since `ProfilesSet` needs High integrity.

use serde::Deserialize;
use serde_json::{json, Value};
use supercharge_cli::tools::profiles::args_for;
use supercharge_cli::{call, Server};
use supercharge_core::profiles::{valid_trigger, DialLevel, Profile, ProfilesState, RecorderSensitivity};
use supercharge_core::protocol::{Request, Response};

/// The UAC prompt plus two pipe calls; past this the CLI is treated as hung.
const TIMEOUT_MS: u32 = 60_000;

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ProfileIn {
    pub id: String,
    pub name: String,
    pub level: DialLevel,
    pub pause_cleaner: bool,
    pub recorder: RecorderSensitivity,
    pub games: bool,
    pub triggers: Vec<String>,
}

fn to_json(state: &ProfilesState) -> Value {
    let profiles: Vec<Value> = state
        .profiles
        .iter()
        .map(|p| json!({ "id": p.id, "name": p.name, "level": p.level, "pauseCleaner": p.pause_cleaner, "recorder": p.recorder, "games": p.games, "triggers": p.triggers }))
        .collect();
    let active = state.active.as_ref().map(|a| {
        let mut v = json!({ "id": a.id, "app": a.app, "sinceT": a.since_t });
        if let Some(level) = a.previous {
            v["previous"] = json!(level);
        }
        v
    });
    json!({ "enabled": state.enabled, "profiles": profiles, "active": active, "service": true })
}

/// `profile-set` arguments that make the service's list exactly `profiles`.
fn set_args(enabled: bool, profiles: Vec<ProfileIn>, current: &[Profile]) -> Result<Vec<String>, String> {
    if let Some(bad) = profiles.iter().flat_map(|p| &p.triggers).find(|t| !valid_trigger(t)) {
        return Err(format!("{bad:?} is not a program name like python.exe"));
    }
    let list: Vec<Profile> = profiles
        .into_iter()
        .map(|p| Profile { id: p.id, name: p.name, level: p.level, pause_cleaner: p.pause_cleaner, recorder: p.recorder, games: p.games, triggers: p.triggers })
        .collect();
    let remove: Vec<String> = current.iter().filter(|c| !list.iter().any(|p| p.id == c.id)).map(|c| c.id.clone()).collect();
    Ok(std::iter::once("profile-set".to_string()).chain(args_for(enabled, &list, &remove)).collect())
}

fn failed(message: impl Into<String>) -> Value {
    json!({ "ok": false, "message": message.into() })
}

fn current() -> Result<ProfilesState, String> {
    match call(Server::Service, &Request::ProfilesGet) {
        Ok(Response::Profiles { state }) => Ok(state),
        Ok(other) => Err(format!("unexpected reply: {other:?}")),
        Err(e) => Err(e),
    }
}

async fn blocking<T: Send + 'static>(f: impl FnOnce() -> T + Send + 'static) -> Result<T, String> {
    tauri::async_runtime::spawn_blocking(f).await.map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn profiles_get() -> Result<Value, String> {
    blocking(|| current().map_or_else(|_| json!({ "enabled": false, "profiles": [], "active": null, "service": false }), |s| to_json(&s))).await
}

#[tauri::command]
pub async fn profiles_set(enabled: bool, profiles: Vec<ProfileIn>) -> Result<Value, String> {
    blocking(move || {
        let args = current().and_then(|s| set_args(enabled, profiles, &s.profiles));
        match args.and_then(|a| crate::apply::run_cli_elevated(a, TIMEOUT_MS)) {
            Ok(v) if v["ok"] == true => json!({ "ok": true }),
            Ok(v) => failed(v["message"].as_str().unwrap_or("profile-set gave no reason")),
            Err(e) => failed(e),
        }
    })
    .await
}

/// Allowed unelevated: it only goes back to the settings before the switch (R21).
#[tauri::command]
pub async fn profile_undo() -> Result<Value, String> {
    blocking(|| match call(Server::Service, &Request::ProfileUndo) {
        Ok(Response::Profiles { .. }) => json!({ "ok": true }),
        Ok(Response::Error { detail, .. }) => failed(detail.unwrap_or_else(|| "the service refused the undo".into())),
        Ok(other) => failed(format!("unexpected reply: {other:?}")),
        Err(e) => failed(e),
    })
    .await
}

#[cfg(test)]
mod tests {
    use super::*;
    use supercharge_core::profiles::ActiveProfile;

    fn gaming() -> Profile {
        Profile { id: "gaming".into(), name: "Gaming".into(), level: DialLevel::Max, pause_cleaner: true, recorder: RecorderSensitivity::Sensitive, games: true, triggers: vec![] }
    }

    fn incoming(v: Value) -> ProfileIn {
        serde_json::from_value(v).unwrap()
    }

    #[test]
    fn profiles_get_answers_camel_case_with_the_active_profile() {
        let mut s = ProfilesState { enabled: true, profiles: vec![gaming()], active: None };
        let v = to_json(&s);
        assert_eq!(v["profiles"][0], json!({ "id": "gaming", "name": "Gaming", "level": "max", "pauseCleaner": true, "recorder": "sensitive", "games": true, "triggers": [] }));
        assert_eq!((v["enabled"].as_bool(), v["active"].clone(), v["service"].as_bool()), (Some(true), Value::Null, Some(true)));
        s.active = Some(ActiveProfile { id: "gaming".into(), app: "Fortnite".into(), since_t: 100, previous: None });
        assert_eq!(to_json(&s)["active"], json!({ "id": "gaming", "app": "Fortnite", "sinceT": 100 }), "previous is left out when unknown");
        s.active.as_mut().unwrap().previous = Some(DialLevel::Balanced);
        assert_eq!(to_json(&s)["active"]["previous"], "balanced");
    }

    #[test]
    fn p3_the_sheet_saves_through_one_profile_set_and_bad_names_never_reach_uac() {
        let ai = incoming(json!({ "id": "ai", "name": "AI", "level": "surge", "pauseCleaner": false, "recorder": "normal", "games": false, "triggers": ["python.exe", "LM Studio.exe"] }));
        let args = set_args(false, vec![ai.clone()], &[gaming()]).unwrap();
        assert_eq!(args[..3], ["profile-set", "--enabled", "off"]);
        assert!(args.windows(2).any(|w| w == ["--triggers", "python.exe,LM Studio.exe"]), "{args:?}");
        assert!(args.windows(2).any(|w| w == ["--remove", "gaming"]), "a profile left out of the sheet is removed");
        let mut bad = ai;
        bad.triggers = vec![r"C:\Tools\evil.exe".into()];
        assert!(set_args(true, vec![bad], &[]).unwrap_err().contains("evil"));
        assert!(serde_json::from_value::<ProfileIn>(json!({ "id": "x", "name": "X", "level": "turbo", "pauseCleaner": false, "recorder": "normal", "games": false, "triggers": [] })).is_err());
    }
}
