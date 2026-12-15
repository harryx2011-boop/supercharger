//! One-way sync from optimizerDuck (spec v0.5-library-sync, A5): a change-notification watcher on its
//! History folder (no polling), a debounced `od-sync` event, and `od_sync_state` for the app.
//! Reads only: the folder is never written, and files open with std's default sharing.

mod cache;
mod debounce;

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use std::time::{Instant, UNIX_EPOCH};

use serde_json::{json, Map, Value};
use supercharge_tweaks::catalog::{self, Tweak};
use supercharge_tweaks::od_merge::merge;
use supercharge_tweaks::od_sync::parse_all;
use supercharge_tweaks::system::Real;
use tauri::{AppHandle, Emitter};
use windows_sys::Win32::Foundation::{INVALID_HANDLE_VALUE, WAIT_OBJECT_0, WAIT_TIMEOUT};
use windows_sys::Win32::Storage::FileSystem::{
    FindCloseChangeNotification, FindFirstChangeNotificationW, FindNextChangeNotification, FILE_NOTIFY_CHANGE_FILE_NAME,
    FILE_NOTIFY_CHANGE_LAST_WRITE, FILE_NOTIFY_CHANGE_SIZE,
};
use windows_sys::Win32::System::Threading::{WaitForSingleObject, INFINITE};

use cache::FileCache;
use debounce::Debounce;

pub const EVENT: &str = "od-sync";

static CACHE: Mutex<FileCache> = Mutex::new(FileCache::new());
static WATCHING: AtomicBool = AtomicBool::new(false);

/// `%LOCALAPPDATA%\optimizerDuck\History`, when LOCALAPPDATA is set.
fn folder() -> Option<PathBuf> {
    std::env::var_os("LOCALAPPDATA").map(|d| PathBuf::from(d).join(r"optimizerDuck\History"))
}

fn listing(dir: &Path) -> Vec<cache::Entry> {
    let Ok(entries) = std::fs::read_dir(dir) else { return vec![] };
    entries
        .flatten()
        .filter(|e| e.path().extension().is_some_and(|x| x.eq_ignore_ascii_case("json")))
        .filter_map(|e| {
            let m = e.metadata().ok()?;
            let at = m.modified().ok()?.duration_since(UNIX_EPOCH).map_or(0, |d| d.as_nanos());
            Some((e.file_name().to_string_lossy().into_owned(), m.len(), at))
        })
        .collect()
}

/// The sync result for `dir`; a missing folder is `enabled: false`, not an error (spec S31).
fn state_for(dir: Option<&Path>, cache: &mut FileCache) -> Value {
    let Some(dir) = dir.filter(|d| d.is_dir()) else {
        return json!({ "enabled": false, "byKey": {}, "unknownKeys": [], "unreadable": [], "unsupported": [] });
    };
    cache.refresh(&listing(dir), |name| std::fs::read_to_string(dir.join(name)).ok());
    let parsed = parse_all(&cache.files());
    let tweaks = &catalog::load().tweaks;
    let mut by_key = Map::new();
    for r in &parsed.records {
        let entries: Vec<&Tweak> = tweaks.iter().filter(|t| t.od_key.as_deref() == Some(r.key.as_str())).collect();
        by_key.insert(r.key.clone(), serde_json::to_value(merge(r, &Real, &entries)).unwrap_or(Value::Null));
    }
    json!({ "enabled": true, "byKey": by_key, "unknownKeys": parsed.unknown_keys, "unreadable": parsed.unreadable, "unsupported": parsed.unsupported })
}

/// The current sync state; also starts the watcher when the folder has appeared since app start (S31).
#[tauri::command]
pub async fn od_sync_state(app: AppHandle) -> Result<Value, String> {
    ensure_watch(&app);
    tauri::async_runtime::spawn_blocking(|| state_for(folder().as_deref(), &mut CACHE.lock().unwrap_or_else(|e| e.into_inner())))
        .await
        .map_err(|e| e.to_string())
}

pub fn setup(app: &AppHandle) {
    ensure_watch(app);
}

fn ensure_watch(app: &AppHandle) {
    let Some(dir) = folder().filter(|d| d.is_dir()) else { return };
    if WATCHING.swap(true, Ordering::SeqCst) {
        return;
    }
    let app = app.clone();
    std::thread::spawn(move || {
        watch(&app, &dir);
        WATCHING.store(false, Ordering::SeqCst);
    });
}

/// Blocks on Windows' change notification; a burst of changes emits one `od-sync` after `debounce::QUIET`.
fn watch(app: &AppHandle, dir: &Path) {
    let wide: Vec<u16> = dir.as_os_str().encode_wide_nul();
    let filter = FILE_NOTIFY_CHANGE_FILE_NAME | FILE_NOTIFY_CHANGE_LAST_WRITE | FILE_NOTIFY_CHANGE_SIZE;
    let h = unsafe { FindFirstChangeNotificationW(wide.as_ptr(), 0, filter) };
    if h == INVALID_HANDLE_VALUE {
        return;
    }
    let mut d = Debounce::default();
    loop {
        let timeout = d.wait(Instant::now()).map_or(INFINITE, |w| u32::try_from(w.as_millis()).unwrap_or(INFINITE));
        match unsafe { WaitForSingleObject(h, timeout) } {
            WAIT_OBJECT_0 => {
                d.event(Instant::now());
                if unsafe { FindNextChangeNotification(h) } == 0 {
                    break;
                }
            }
            WAIT_TIMEOUT => {
                if d.take_due(Instant::now()) {
                    let _ = app.emit(EVENT, ());
                }
            }
            _ => break,
        }
    }
    unsafe { FindCloseChangeNotification(h) };
}

trait WideNul {
    fn encode_wide_nul(&self) -> Vec<u16>;
}

impl WideNul for std::ffi::OsStr {
    fn encode_wide_nul(&self) -> Vec<u16> {
        use std::os::windows::ffi::OsStrExt;
        self.encode_wide().chain(Some(0)).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn s31_a_missing_folder_is_sync_off_not_an_error() {
        let mut c = FileCache::default();
        for dir in [None, Some(Path::new(r"C:\definitely\not\here\History"))] {
            let v = state_for(dir, &mut c);
            assert_eq!((v["enabled"].as_bool(), v["byKey"].as_object().map(|m| m.len())), (Some(false), Some(0)));
        }
    }

    #[test]
    fn s34_the_sync_sources_hold_no_timer_loop() {
        let banned = [["thread::", "sleep"].concat(), ["set", "Interval"].concat(), ["time::", "interval"].concat()];
        for (name, src) in [("od_sync.rs", include_str!("od_sync.rs")), ("debounce.rs", include_str!("od_sync/debounce.rs")), ("cache.rs", include_str!("od_sync/cache.rs"))] {
            for b in &banned {
                assert!(!src.contains(b.as_str()), "{name} contains {b}");
            }
        }
    }

    #[test]
    fn a_real_folder_gives_a_verdict_per_key() {
        let dir = std::env::temp_dir().join(format!("od-sync-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let rec = r#"{"OptimizationKey":"DisableCopilot","AppliedAt":"2026-11-18T10:00:00Z","AppVersion":"2.29.0","Operation":"Apply","RevertedAt":"2026-11-18T11:00:00Z","Outcome":"Success","FailedCount":0,"Steps":[]}"#;
        std::fs::write(dir.join("a.json"), rec).unwrap();
        let v = state_for(Some(&dir), &mut FileCache::default());
        std::fs::remove_dir_all(&dir).ok();
        assert_eq!(v["enabled"], true);
        assert_eq!(v["byKey"]["DisableCopilot"]["verdict"], "reverted");
    }
}
