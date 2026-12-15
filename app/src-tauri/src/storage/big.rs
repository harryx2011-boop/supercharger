//! Big-folder mover (plan 2026-11-09-v0.3, goal 8): game libraries (Steam, Epic) and AI model
//! folders (Ollama, Hugging Face, LM Studio) to another drive and back. Model folders move through
//! the tool's own setting; games keep their path as a junction. The move is recorded in
//! `moves.json` (the same record known-folder moves use), so move back works after a restart and
//! the Safety page lists it. An app that is running refuses the move.

mod find;
mod mover;

use super::jobs::{self, Progress};
use super::known::{self, Move};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use tauri::AppHandle;
use winreg::enums::{HKEY_CURRENT_USER, KEY_SET_VALUE};
use winreg::RegKey;

#[derive(Debug, Clone)]
pub struct Folder {
    pub id: String,
    pub kind: &'static str,
    pub name: String,
    pub path: PathBuf,
    pub bytes: u64,
    pub running: bool,
    pub moved_from: Option<String>,
}

/// `(kind, app that must be closed, its process names)`.
const APPS: &[(&str, &str, &[&str])] = &[
    ("steam", "Steam", &["steam.exe"]),
    ("epic", "the Epic Games Launcher", &["EpicGamesLauncher.exe"]),
    ("ollama", "Ollama", &["ollama.exe", "ollama app.exe"]),
    ("hf", "", &[]),
    ("lmstudio", "LM Studio", &["LM Studio.exe"]),
];

fn kind_of(id: &str) -> Option<&'static str> {
    let kind = id.split_once(':').map_or(id, |(k, _)| k);
    APPS.iter().map(|(k, _, _)| *k).find(|k| *k == kind && (id.contains(':') == matches!(kind, "steam" | "epic")))
}

fn how(kind: &str) -> &'static str {
    if matches!(kind, "steam" | "epic") { "junction" } else { "setting" }
}

fn home() -> PathBuf {
    std::env::var_os("USERPROFILE").map(PathBuf::from).unwrap_or_default()
}

fn user_env(name: &str) -> Option<String> {
    RegKey::predef(HKEY_CURRENT_USER).open_subkey("Environment").and_then(|k| k.get_value::<String, _>(name)).ok().or_else(|| std::env::var(name).ok())
}

fn set_user_env(name: &str, value: &Path) -> Result<(), String> {
    use windows_sys::Win32::UI::WindowsAndMessaging::{SendMessageTimeoutW, HWND_BROADCAST, SMTO_ABORTIFHUNG, WM_SETTINGCHANGE};
    let key = RegKey::predef(HKEY_CURRENT_USER).open_subkey_with_flags("Environment", KEY_SET_VALUE).map_err(|e| e.to_string())?;
    key.set_value(name, &value.display().to_string()).map_err(|e| format!("cannot set {name}: {e}"))?;
    let w: Vec<u16> = "Environment".encode_utf16().chain([0]).collect();
    let mut res = 0usize;
    unsafe { SendMessageTimeoutW(HWND_BROADCAST, WM_SETTINGCHANGE, 0, w.as_ptr() as isize, SMTO_ABORTIFHUNG, 3000, &mut res) };
    Ok(())
}

fn lmstudio_settings() -> PathBuf {
    home().join(r".lmstudio\settings.json")
}

fn set_lmstudio(path: &Path) -> Result<(), String> {
    let file = lmstudio_settings();
    let mut v: Value = std::fs::read_to_string(&file).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_else(|| json!({}));
    v["downloadsFolder"] = path.display().to_string().into();
    crate::bench::save_json(&file, &v)
}

/// Points one tool's folder setting at a path.
type SetFolder = Box<dyn Fn(&Path) -> Result<(), String>>;

/// The tool's own setting for a model folder; `None` for games (a junction).
fn switch_for(kind: &str) -> Option<SetFolder> {
    match kind {
        "ollama" => Some(Box::new(|p| set_user_env("OLLAMA_MODELS", p))),
        "hf" => Some(Box::new(|p| set_user_env("HF_HOME", p))),
        "lmstudio" => Some(Box::new(set_lmstudio)),
        _ => None,
    }
}

fn read_dir_files(dir: &Path, ext: &str) -> Vec<String> {
    let Ok(rd) = std::fs::read_dir(dir) else { return vec![] };
    rd.flatten().filter(|e| e.path().extension().is_some_and(|x| x.eq_ignore_ascii_case(ext))).filter_map(|e| std::fs::read_to_string(e.path()).ok()).collect()
}

fn games() -> Vec<(&'static str, find::Game)> {
    let steam = RegKey::predef(HKEY_CURRENT_USER).open_subkey(r"Software\Valve\Steam").and_then(|k| k.get_value::<String, _>("SteamPath")).map(|p| PathBuf::from(p.replace('/', "\\")));
    let steam = steam.unwrap_or_else(|_| PathBuf::from(r"C:\Program Files (x86)\Steam"));
    let vdf = std::fs::read_to_string(steam.join(r"steamapps\libraryfolders.vdf")).unwrap_or_default();
    let mut out: Vec<(&str, find::Game)> = vec![];
    for lib in find::vdf_libraries(&vdf) {
        out.extend(read_dir_files(&lib.join("steamapps"), "acf").iter().filter_map(|t| find::acf_game(t, &lib)).map(|g| ("steam", g)));
    }
    let epic = supercharge_tweaks::program_data().ok().map(|p| p.join(r"Epic\EpicGamesLauncher\Data\Manifests")).unwrap_or_default();
    let mut seen: Vec<String> = vec![];
    for g in read_dir_files(&epic, "item").iter().filter_map(|t| find::epic_game(t)) {
        let key = g.path.display().to_string().to_lowercase();
        if !seen.contains(&key) {
            seen.push(key);
            out.push(("epic", g));
        }
    }
    out
}

fn model_dirs() -> Vec<(&'static str, &'static str, PathBuf)> {
    let h = home();
    let lm = std::fs::read_to_string(lmstudio_settings()).ok();
    vec![
        ("ollama", "Ollama models", find::ollama_dir(user_env("OLLAMA_MODELS").as_deref(), &h)),
        ("hf", "Hugging Face cache", find::hf_dir(user_env("HF_HOME").as_deref(), &h)),
        ("lmstudio", "LM Studio models", find::lmstudio_dir(lm.as_deref(), &h)),
    ]
}

pub fn folders() -> Vec<Folder> {
    let moves = known::load_moves();
    let names = crate::notify::process_names(&mut sysinfo::System::new());
    let running = |kind: &str| APPS.iter().find(|(k, _, _)| *k == kind).is_some_and(|(_, _, exes)| exes.iter().any(|x| names.iter().any(|n| n.eq_ignore_ascii_case(x))));
    let mut out: Vec<Folder> = games().into_iter().map(|(kind, g)| Folder { id: g.id, kind, name: g.name, path: g.path, bytes: g.bytes, running: false, moved_from: None }).collect();
    out.extend(model_dirs().into_iter().filter(|(_, _, p)| p.is_dir()).map(|(kind, name, p)| Folder { id: kind.into(), kind, name: name.into(), bytes: super::walk::size(&p), path: p, running: false, moved_from: None }));
    for f in &mut out {
        f.running = running(f.kind);
        if let Some(m) = moves.get(&f.id) {
            f.moved_from = Some(m.from.clone());
            f.path = PathBuf::from(&m.to);
        }
    }
    out
}

pub fn to_json(f: &Folder) -> Value {
    let mut v = json!({ "id": f.id, "kind": f.kind, "name": f.name, "path": f.path.display().to_string(), "bytes": f.bytes, "how": how(f.kind), "running": f.running });
    if let Some(m) = &f.moved_from {
        v["movedFrom"] = m.clone().into();
    }
    v
}

/// Why a folder cannot move (or move back) now.
fn refuse(kind: &str, running: bool) -> Result<(), String> {
    match APPS.iter().find(|(k, _, _)| *k == kind) {
        Some((_, app, _)) if running => Err(format!("Close {app} first, then try again")),
        _ => Ok(()),
    }
}

fn now_ms() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis() as i64)
}

fn move_one(f: &Folder, target: &Path, p: &Progress) -> Result<(), String> {
    let record = || {
        let mut m = known::load_moves();
        m.insert(f.id.clone(), Move { from: f.path.display().to_string(), to: target.display().to_string(), t: now_ms() });
        known::save_moves(&m)
    };
    mover::move_to(&f.path, target, switch_for(f.kind).as_deref(), &record, p)
}

fn back(id: &str, p: &Progress) -> Result<(), String> {
    let kind = kind_of(id).ok_or("not a big folder")?;
    let m = known::load_moves().get(id).cloned().ok_or("Supercharger did not move this folder")?;
    let running = folders().iter().any(|f| f.id == id && f.running);
    refuse(kind, running)?;
    let forget = || {
        let mut all = known::load_moves();
        all.remove(id);
        known::save_moves(&all)
    };
    mover::move_back(Path::new(&m.from), Path::new(&m.to), switch_for(kind).as_deref(), &forget, p)
}

/// Move back without progress events (the Safety page's Undo).
pub fn move_back_now(id: &str) -> Result<(), String> {
    back(id, &Progress::default())
}

fn done(r: Result<(), String>) -> Result<Value, String> {
    r.map(|()| json!({ "ok": true }))
}

#[tauri::command]
pub async fn storage_big_folders() -> Result<Value, String> {
    super::blocking(|| folders().iter().map(to_json).collect::<Vec<_>>().into()).await
}

#[tauri::command]
pub async fn storage_big_move(app: AppHandle, id: String, target: String) -> Result<Value, String> {
    let target = PathBuf::from(target);
    let f = super::blocking(move || folders().into_iter().find(|f| f.id == id)).await?.ok_or("Supercharger does not list that folder")?;
    if f.moved_from.is_some() {
        return Err("this folder was already moved; move it back first".into());
    }
    refuse(f.kind, f.running)?;
    known::validate_target(&target, &f.path, &[])?;
    Ok(json!({ "jobId": jobs::start("move", true, super::emitter(app), move |p| done(move_one(&f, &target, p))) }))
}

#[tauri::command]
pub async fn storage_big_move_back(app: AppHandle, id: String) -> Result<Value, String> {
    kind_of(&id).ok_or("not a big folder")?;
    if !known::load_moves().contains_key(&id) {
        return Err("Supercharger did not move this folder".into());
    }
    Ok(json!({ "jobId": jobs::start("move", true, super::emitter(app), move |p| done(back(&id, p))) }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn c5_a_running_app_refuses_the_move() {
        assert!(refuse("steam", true).unwrap_err().contains("Close Steam"));
        assert!(refuse("lmstudio", true).unwrap_err().contains("Close LM Studio"));
        assert!(refuse("steam", false).is_ok());
        assert_eq!(kind_of("steam:322170"), Some("steam"));
        assert_eq!(kind_of("ollama"), Some("ollama"));
        assert_eq!(kind_of("downloads"), None, "known folders move back through their own path");
        assert_eq!(kind_of("steam"), None);
        assert_eq!(kind_of("ollama:x"), None);
        assert_eq!((how("epic"), how("hf")), ("junction", "setting"));
    }

    #[test]
    #[ignore = "walks this PC's model folders for their size"]
    fn live_big_folders_on_this_pc_read_only() {
        for f in folders() {
            println!("{}", to_json(&f));
        }
    }
}
