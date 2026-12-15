//! `profile-set` (plan 2026-11-09-v0.3, goal 12). `ProfilesSet` needs a High-integrity client,
//! since a profile's level can raise GPU power, so the app edits profiles through this elevated
//! tool: it reads `ProfilesGet`, merges the typed flags, then sends `ProfilesSet`.
//!
//! `--enabled on|off`; any number of `--id <id> [--name <n>] [--level quiet|balanced|max|surge]
//! [--pause-cleaner on|off] [--recorder normal|sensitive] [--games on|off] [--triggers a.exe,b.exe]`
//! groups, each opened by its `--id`; `--remove <id>`, repeatable; `--out <file>`.

use serde_json::{json, Value};
use supercharge_core::profiles::{valid_trigger, DialLevel, Profile, ProfilesState, RecorderSensitivity};
use supercharge_core::protocol::{ErrorCode, Request, Response};
use supercharge_tweaks::sys::is_elevated;

use super::gpu_tools::{finish, open_out};
use crate::{call, Server};

#[derive(Debug, Default, PartialEq)]
pub struct Edit {
    pub id: String,
    pub name: Option<String>,
    pub level: Option<DialLevel>,
    pub pause_cleaner: Option<bool>,
    pub recorder: Option<RecorderSensitivity>,
    pub games: Option<bool>,
    pub triggers: Option<Vec<String>>,
}

#[derive(Debug, Default, PartialEq)]
pub struct Plan {
    pub enabled: Option<bool>,
    pub edits: Vec<Edit>,
    pub remove: Vec<String>,
}

fn on_off(flag: &str, v: &str) -> Result<bool, String> {
    match v {
        "on" => Ok(true),
        "off" => Ok(false),
        _ => Err(format!("{flag} must be on or off")),
    }
}

fn valid_id(id: &str) -> bool {
    (1..=64).contains(&id.len()) && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
}

fn recorder(v: &str) -> Result<RecorderSensitivity, String> {
    match v {
        "normal" => Ok(RecorderSensitivity::Normal),
        "sensitive" => Ok(RecorderSensitivity::Sensitive),
        _ => Err("--recorder must be normal or sensitive".into()),
    }
}

fn triggers(v: &str) -> Result<Vec<String>, String> {
    let list: Vec<String> = v.split(',').map(str::trim).filter(|t| !t.is_empty()).map(String::from).collect();
    match list.iter().find(|t| !valid_trigger(t)) {
        Some(bad) => Err(format!("{bad:?} is not a program name like python.exe")),
        None => Ok(list),
    }
}

/// Known flags only, each with a typed value.
pub fn parse(args: &[String]) -> Result<Plan, String> {
    let mut plan = Plan::default();
    for pair in args.chunks(2) {
        let flag = pair[0].as_str();
        let v = pair.get(1).ok_or(format!("{flag} needs a value"))?.as_str();
        if flag == "--id" {
            if !valid_id(v) {
                return Err(format!("{v:?} is not a profile id"));
            }
            plan.edits.push(Edit { id: v.into(), ..Edit::default() });
            continue;
        }
        let edit = plan.edits.last_mut();
        match (flag, edit) {
            ("--out", _) => {}
            ("--enabled", _) => plan.enabled = Some(on_off(flag, v)?),
            ("--remove", _) => plan.remove.push(v.into()),
            ("--name", Some(e)) if (1..=64).contains(&v.trim().len()) => e.name = Some(v.trim().into()),
            ("--name", Some(_)) => return Err("--name must not be empty".into()),
            ("--level", Some(e)) => e.level = Some(DialLevel::parse(v).ok_or("--level must be quiet, balanced, max or surge")?),
            ("--pause-cleaner", Some(e)) => e.pause_cleaner = Some(on_off(flag, v)?),
            ("--recorder", Some(e)) => e.recorder = Some(recorder(v)?),
            ("--games", Some(e)) => e.games = Some(on_off(flag, v)?),
            ("--triggers", Some(e)) => e.triggers = Some(triggers(v)?),
            ("--name" | "--level" | "--pause-cleaner" | "--recorder" | "--games" | "--triggers", None) => return Err(format!("{flag} must follow --id")),
            _ => return Err(format!("profile-set: unknown argument {flag:?}")),
        }
    }
    if plan.enabled.is_none() && plan.edits.is_empty() && plan.remove.is_empty() {
        return Err("usage: profile-set --enabled on|off | --id <id> --name <n> --level <l> ... | --remove <id>, then --out <file>".into());
    }
    Ok(plan)
}

/// The service's profiles with `plan` applied: edits change only the fields they name, new ids
/// are added at the end (they need a name and a level), removed ids go.
pub fn merge(state: ProfilesState, plan: &Plan) -> Result<(bool, Vec<Profile>), String> {
    let mut profiles = state.profiles;
    profiles.retain(|p| !plan.remove.contains(&p.id));
    for e in &plan.edits {
        let at = match profiles.iter().position(|p| p.id == e.id) {
            Some(at) => at,
            None => {
                let (Some(name), Some(level)) = (e.name.clone(), e.level) else { return Err(format!("new profile {} needs --name and --level", e.id)) };
                profiles.push(Profile { id: e.id.clone(), name, level, pause_cleaner: false, recorder: RecorderSensitivity::Normal, games: false, triggers: vec![] });
                profiles.len() - 1
            }
        };
        let p = &mut profiles[at];
        if let Some(name) = &e.name {
            p.name.clone_from(name);
        }
        if let Some(triggers) = &e.triggers {
            p.triggers.clone_from(triggers);
        }
        p.level = e.level.unwrap_or(p.level);
        p.pause_cleaner = e.pause_cleaner.unwrap_or(p.pause_cleaner);
        p.recorder = e.recorder.unwrap_or(p.recorder);
        p.games = e.games.unwrap_or(p.games);
    }
    Ok((plan.enabled.unwrap_or(state.enabled), profiles))
}

/// The flags (after `profile-set`) that set every field of `profiles` and remove `remove`.
pub fn args_for(enabled: bool, profiles: &[Profile], remove: &[String]) -> Vec<String> {
    let on = |b: bool| if b { "on" } else { "off" }.to_string();
    let mut a = vec!["--enabled".to_string(), on(enabled)];
    for p in profiles {
        let recorder = if p.recorder == RecorderSensitivity::Sensitive { "sensitive" } else { "normal" };
        a.extend(["--id".into(), p.id.clone(), "--name".into(), p.name.clone(), "--level".into(), p.level.name().into()]);
        a.extend(["--pause-cleaner".into(), on(p.pause_cleaner), "--recorder".into(), recorder.into(), "--games".into(), on(p.games)]);
        a.extend(["--triggers".into(), p.triggers.join(",")]);
    }
    for id in remove {
        a.extend(["--remove".into(), id.clone()]);
    }
    a
}

fn failed(message: impl Into<String>) -> Value {
    json!({ "ok": false, "message": message.into() })
}

fn reply(r: Result<Response, String>) -> Result<ProfilesState, String> {
    match r {
        Ok(Response::Profiles { state }) => Ok(state),
        Ok(Response::Error { code: ErrorCode::NeedsElevation, .. }) => Err("changing profiles needs administrator rights (the UAC prompt)".into()),
        Ok(Response::Error { detail, .. }) => Err(format!("the service refused the profiles{}", detail.map(|d| format!(": {d}")).unwrap_or_default())),
        Ok(other) => Err(format!("unexpected reply: {other:?}")),
        Err(e) => Err(e),
    }
}

fn execute(args: &[String]) -> Value {
    if !is_elevated() {
        return failed("changing profiles needs administrator rights (the UAC prompt)");
    }
    let plan = match parse(args) {
        Ok(p) => p,
        Err(e) => return failed(e),
    };
    let set = reply(call(Server::Service, &Request::ProfilesGet))
        .and_then(|state| merge(state, &plan))
        .and_then(|(enabled, profiles)| reply(call(Server::Service, &Request::ProfilesSet { enabled, profiles })));
    match set {
        Ok(state) => json!({ "ok": true, "enabled": state.enabled, "profiles": state.profiles.len() }),
        Err(e) => failed(e),
    }
}

pub fn run(args: &[String]) -> i32 {
    match open_out(args) {
        Ok(out) => finish(out, &execute(args)),
        Err(code) => code,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn argv(s: &str) -> Vec<String> {
        s.split(' ').map(String::from).collect()
    }

    fn gaming() -> Profile {
        Profile {
            id: "gaming".into(),
            name: "Gaming".into(),
            level: DialLevel::Max,
            pause_cleaner: true,
            recorder: RecorderSensitivity::Sensitive,
            games: true,
            triggers: vec![],
        }
    }

    fn state(profiles: Vec<Profile>) -> ProfilesState {
        ProfilesState { enabled: true, profiles, active: None }
    }

    #[test]
    fn p3_groups_open_at_each_id_and_flags_are_typed() {
        let p = parse(&argv("--enabled off --id ai --level surge --triggers python.exe,ollama.exe --id gaming --games off --remove old --out o")).unwrap();
        assert_eq!(p.enabled, Some(false));
        assert_eq!(p.remove, ["old"]);
        assert_eq!(p.edits[0], Edit { id: "ai".into(), level: Some(DialLevel::Surge), triggers: Some(vec!["python.exe".into(), "ollama.exe".into()]), ..Edit::default() });
        assert_eq!(p.edits[1], Edit { id: "gaming".into(), games: Some(false), ..Edit::default() });
        for bad in [
            "--level max --out o",
            "--id ai --level turbo --out o",
            "--id ai --games maybe --out o",
            "--id ai --triggers C:\\x\\python.exe --out o",
            "--id ai --triggers a.exe;calc --out o",
            "--id a/b --out o",
            "--id ai --run cmd.exe --out o",
            "--out o",
        ] {
            assert!(parse(&argv(bad)).is_err(), "{bad}");
        }
    }

    #[test]
    fn merge_keeps_unset_fields_adds_new_profiles_and_removes() {
        let p = parse(&argv("--id gaming --level quiet --id work --name Work --level balanced --triggers code.exe --out o")).unwrap();
        let (enabled, merged) = merge(state(vec![gaming()]), &p).unwrap();
        assert!(enabled, "unchanged without --enabled");
        assert_eq!(merged[0], Profile { level: DialLevel::Quiet, ..gaming() });
        assert_eq!((merged[1].name.as_str(), merged[1].level, merged[1].games, merged[1].triggers.clone()), ("Work", DialLevel::Balanced, false, vec!["code.exe".to_string()]));
        assert!(merge(state(vec![]), &parse(&argv("--id new --level max --out o")).unwrap()).unwrap_err().contains("name"));
        let (_, left) = merge(state(vec![gaming()]), &parse(&argv("--remove gaming --out o")).unwrap()).unwrap();
        assert!(left.is_empty());
    }

    #[test]
    fn the_app_flags_round_trip_to_the_same_list() {
        let mut ai = gaming();
        (ai.id, ai.name, ai.games, ai.triggers) = ("ai".into(), "AI Tools".into(), false, vec!["LM Studio.exe".into(), "claude.exe".into()]);
        let args = args_for(false, &[ai.clone(), gaming()], &["old".into()]);
        let (enabled, merged) = merge(state(vec![gaming()]), &parse(&args).unwrap()).unwrap();
        assert_eq!((enabled, merged), (false, vec![gaming(), ai]), "existing profiles keep their place");
    }

    #[test]
    fn unelevated_runs_are_refused_before_touching_anything() {
        let out = std::env::temp_dir().join(format!("supercharge-profile-set-{}.json", std::process::id()));
        let _ = std::fs::remove_file(&out);
        let code = run(&["--enabled".into(), "off".into(), "--out".into(), out.display().to_string()]);
        let v: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(&out).unwrap()).unwrap();
        std::fs::remove_file(&out).unwrap();
        assert_eq!((code, v["ok"].as_bool()), (1, Some(false)));
        assert!(v["message"].as_str().unwrap().contains("administrator"), "{v}");
    }
}
