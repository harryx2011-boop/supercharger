//! Auto profiles (plan 2026-11-09-v0.3, goal 12): every 2 s the watcher reads the process names
//! (a ToolHelp snapshot; no second ETW session, so the per-machine limit is never hit) and switches
//! the dial level on its own. Reads names only and never starts or ends a process (R21).

mod files;
mod machine;
mod power;
mod runtime;

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, MutexGuard};
use std::time::Duration;

use supercharge_core::profiles::{DialLevel, Profile, RecorderSensitivity};
use supercharge_core::protocol::{Request, Response};
use windows_sys::Win32::Foundation::{CloseHandle, INVALID_HANDLE_VALUE};
use windows_sys::Win32::System::Diagnostics::ToolHelp::{CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W, TH32CS_SNAPPROCESS};

use runtime::Runtime;

const POLL: Duration = Duration::from_secs(2);

/// Q24 AI triggers that have their own exe. ComfyUI's portable build runs as python.exe.
const AI_TRIGGERS: &[&str] = &["python.exe", "pythonw.exe", "ollama.exe", "ollama app.exe", "LM Studio.exe", "ComfyUI.exe", "claude.exe", "codex.exe"];

static STATE: Mutex<Option<Runtime>> = Mutex::new(None);

/// Gaming first: an earlier profile wins when both match.
pub fn defaults() -> Vec<Profile> {
    vec![
        Profile {
            id: "gaming".into(),
            name: "Gaming".into(),
            level: DialLevel::Max,
            pause_cleaner: true,
            recorder: RecorderSensitivity::Sensitive,
            games: true,
            triggers: vec![],
        },
        Profile {
            id: "ai".into(),
            name: "AI".into(),
            level: DialLevel::Max,
            pause_cleaner: false,
            recorder: RecorderSensitivity::Normal,
            games: false,
            triggers: AI_TRIGGERS.iter().map(|t| t.to_string()).collect(),
        },
    ]
}

fn runtime() -> MutexGuard<'static, Option<Runtime>> {
    STATE.lock().unwrap_or_else(|p| p.into_inner())
}

/// Runs `f` on the runtime (loaded on first use) and republishes what other modules read.
fn with<T>(f: impl FnOnce(&mut Runtime) -> T) -> T {
    let mut guard = runtime();
    let rt = guard.get_or_insert_with(|| Runtime::new(files::Files::open().map_err(|e| eprintln!("profiles: {e}; not saving")).ok()));
    f(rt)
}

/// `ProfilesSet` arrives here only from a High-integrity client (`verbs::gate`), with exe names
/// and sizes already checked by `decode_request`.
pub fn handle(request: Request, _elevated: bool) -> Response {
    with(|rt| {
        match request {
            Request::ProfilesGet => {}
            Request::ProfilesSet { enabled, profiles } => {
                if let Err(e) = rt.set(enabled, profiles) {
                    return Response::err_detail(supercharge_core::protocol::ErrorCode::BadRequest, e);
                }
            }
            Request::ProfileUndo => rt.undo(&mut power::Windows),
            other => return crate::verbs::not_built(&other),
        }
        Response::Profiles { state: rt.state() }
    })
}

/// Every running process's exe name.
fn process_names() -> Vec<String> {
    let snap = unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) };
    if snap == INVALID_HANDLE_VALUE {
        return vec![];
    }
    let mut names = vec![];
    let mut entry: PROCESSENTRY32W = unsafe { std::mem::zeroed() };
    entry.dwSize = size_of::<PROCESSENTRY32W>() as u32;
    let mut more = unsafe { Process32FirstW(snap, &mut entry) } != 0;
    while more {
        let len = entry.szExeFile.iter().position(|&c| c == 0).unwrap_or(entry.szExeFile.len());
        names.push(String::from_utf16_lossy(&entry.szExeFile[..len]));
        more = unsafe { Process32NextW(snap, &mut entry) } != 0;
    }
    unsafe { CloseHandle(snap) };
    names
}

/// Starts the process watcher; it stops when `stop` is set.
pub fn spawn(stop: &'static AtomicBool) {
    std::thread::spawn(move || {
        while !stop.load(Ordering::SeqCst) {
            let names = process_names();
            let names: Vec<&str> = names.iter().map(String::as_str).collect();
            if let Some(alert) = with(|rt| rt.tick(&mut power::Windows, &names, crate::sampler::now_s())) {
                crate::alerts::push(alert);
            }
            // Surge's Optimize runs after the lock, through the cooldown every caller shares (R13).
            if with(|rt| rt.take_optimize()) {
                let _ = crate::verbs::optimize();
            }
            std::thread::sleep(POLL);
        }
        with(|rt| rt.stop(&mut power::Windows, crate::sampler::now_s()));
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use supercharge_core::protocol::{decode_request, ErrorCode};

    #[test]
    fn p3_a_medium_il_profiles_set_needs_elevation_and_a_bad_exe_name_is_a_bad_request() {
        let set = Request::ProfilesSet { enabled: true, profiles: defaults() };
        assert_eq!(crate::verbs::handle(set, false), Response::err(ErrorCode::NeedsElevation));
        let body = |trigger: &str| {
            let mut p = defaults();
            p[1].triggers = vec![trigger.into()];
            serde_json::to_vec(&Request::ProfilesSet { enabled: true, profiles: p }).unwrap()
        };
        assert!(decode_request(&body("koboldcpp.exe")).is_ok());
        for bad in [r"C:\Tools\evil.exe", "a.exe;calc", "../x.exe", "python"] {
            assert_eq!(decode_request(&body(bad)), Err(ErrorCode::BadRequest), "{bad}");
        }
    }

    #[test]
    fn the_watcher_sees_this_process() {
        let names = process_names();
        assert!(names.iter().any(|n| n.starts_with("supercharge_service") || n.starts_with("supercharge-service")), "{} names", names.len());
    }
}
