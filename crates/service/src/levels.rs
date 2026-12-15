//! Per-area AI levels (plan 2026-11-09-v0.3, AI plan 11b) in `%ProgramData%\Supercharger\levels.json`
//! under the service's SYSTEM + Administrators root. Every area starts at Watch; only a
//! High-integrity client may change one, so an agent cannot raise its own level.

use std::path::PathBuf;
use std::sync::Mutex;

use supercharge_core::protocol::{ErrorCode, Request, Response};
use supercharge_core::tools::{Area, AreaLevel, Level};

pub const AREAS: [Area; 8] = [Area::Memory, Area::Storage, Area::Cpu, Area::Gpu, Area::Tweaks, Area::Services, Area::Diagnose, Area::Queue];
const ROOT_SDDL: &str = "D:P(A;OICI;FA;;;SY)(A;OICI;FA;;;BA)";

/// Serializes read-modify-write of the file.
static WRITE: Mutex<()> = Mutex::new(());

/// One row per area in `AREAS` order. A missing area, or a file that does not parse, is Watch.
pub fn parse(text: &str) -> Vec<AreaLevel> {
    let saved: Vec<AreaLevel> = serde_json::from_str(text).unwrap_or_default();
    AREAS.iter().map(|&area| AreaLevel { area, level: saved.iter().find(|s| s.area == area).map_or(Level::Watch, |s| s.level) }).collect()
}

pub fn set(levels: &mut [AreaLevel], area: Area, level: Level) {
    if let Some(row) = levels.iter_mut().find(|l| l.area == area) {
        row.level = level;
    }
}

fn root() -> Result<PathBuf, String> {
    Ok(crate::store::program_data()?.join("Supercharger"))
}

fn load() -> Vec<AreaLevel> {
    parse(&root().ok().and_then(|r| std::fs::read_to_string(r.join("levels.json")).ok()).unwrap_or_default())
}

fn save(levels: &[AreaLevel]) -> Result<(), String> {
    let root = root()?;
    crate::store::secure_dir(&root, ROOT_SDDL)?;
    let (tmp, path) = (root.join("levels.json.tmp"), root.join("levels.json"));
    std::fs::write(&tmp, serde_json::to_vec(levels).unwrap_or_default()).map_err(|e| format!("cannot write {}: {e}", tmp.display()))?;
    std::fs::rename(&tmp, &path).map_err(|e| format!("cannot replace {}: {e}", path.display()))
}

pub fn handle(request: Request, elevated: bool) -> Response {
    match request {
        Request::LevelsGet => Response::Levels { levels: load() },
        Request::LevelsSet { .. } if !elevated => Response::err(ErrorCode::NeedsElevation),
        Request::LevelsSet { area, level } => {
            let _guard = WRITE.lock().unwrap_or_else(|p| p.into_inner());
            let mut levels = load();
            set(&mut levels, area, level);
            match save(&levels) {
                Ok(()) => Response::Levels { levels },
                Err(e) => Response::err_detail(ErrorCode::BadRequest, e),
            }
        }
        other => crate::verbs::not_built(&other),
    }
}

#[cfg(test)]
#[path = "levels/tests.rs"]
mod tests;
