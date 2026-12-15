//! The folder lock ResourceManager's node tools use (`queue.lock`, `lowered.lock`): create the
//! folder, write an `owner` token, steal it after 10 s untouched. Same protocol, so this port and
//! the gate CLI never write one file at the same time.

use std::fs;
use std::path::Path;
use std::time::{Duration, Instant, SystemTime};

const STALE: Duration = Duration::from_secs(10);

fn owner(lock: &Path) -> Option<String> {
    fs::read_to_string(lock.join("owner")).ok()
}

fn stale(lock: &Path) -> bool {
    fs::metadata(lock).and_then(|m| m.modified()).is_ok_and(|t| SystemTime::now().duration_since(t).is_ok_and(|age| age > STALE))
}

pub fn with_lock<T>(dir: &Path, name: &str, wait: Duration, f: impl FnOnce() -> Result<T, String>) -> Result<T, String> {
    fs::create_dir_all(dir).map_err(|e| format!("cannot create {}: {e}", dir.display()))?;
    let lock = dir.join(name);
    let token = format!("{}-{}", std::process::id(), super::time::now_ms());
    let deadline = Instant::now() + wait;
    loop {
        if fs::create_dir(&lock).is_ok() {
            let _ = fs::write(lock.join("owner"), &token);
            break;
        }
        if stale(&lock) {
            let seen = owner(&lock);
            let gone = dir.join(format!("{name}.stale-{token}"));
            if fs::rename(&lock, &gone).is_ok() {
                if owner(&gone) == seen {
                    let _ = fs::remove_dir_all(&gone);
                } else {
                    let _ = fs::rename(&gone, &lock);
                }
                continue;
            }
        }
        if Instant::now() > deadline {
            return Err(format!("{name} is held by another process; try again"));
        }
        std::thread::sleep(Duration::from_millis(25));
    }
    let out = f();
    if owner(&lock).as_deref() == Some(token.as_str()) {
        let _ = fs::remove_dir_all(&lock);
    }
    out
}
