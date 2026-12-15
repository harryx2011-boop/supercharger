//! Stutter marks (goal 2, threat model R22): a mark snapshots the recorder's window into
//! `%ProgramData%\Supercharger\stutters\<id>.json`. Nothing else writes; ticks stay in memory.
//! One mark per 30 s for every caller. Files are kept 30 days, the newest 100 at most.

use std::path::{Path, PathBuf};

use supercharge_core::diag::{Series, StutterFile, StutterKind};

use super::ring::{Ring, Sample};
use super::suspects::suspects;

pub const COOLDOWN_MS: u64 = 30_000;
pub const KEEP_DAYS: u64 = 30;
pub const KEEP_FILES: usize = 100;
/// SYSTEM and Administrators write, Users read (R10, R22).
pub const STUTTERS_SDDL: &str = "D:P(A;OICI;FA;;;SY)(A;OICI;FA;;;BA)(A;OICI;FR;;;BU)";

#[derive(Default)]
pub struct Cooldown {
    last_ms: Option<u64>,
}

impl Cooldown {
    /// Ok when a mark may go ahead now (and starts the cooldown), else the seconds to wait.
    pub fn take(&mut self, now_ms: u64) -> Result<(), u64> {
        if let Some(wait) = self.last_ms.map(|l| (l + COOLDOWN_MS).saturating_sub(now_ms)).filter(|&w| w > 0) {
            return Err(wait.div_ceil(1_000));
        }
        self.last_ms = Some(now_ms);
        Ok(())
    }
}

#[derive(Default)]
pub struct Recorder {
    ring: Ring,
    cooldown: Cooldown,
}

impl Recorder {
    pub fn tick(&mut self, s: Sample) {
        self.ring.push(s);
    }

    #[cfg(test)]
    pub fn len(&self) -> usize {
        self.ring.window().len()
    }

    /// Snapshots the window and saves it to `dir` (when the service may write there). Err is the
    /// seconds left in the cooldown.
    pub fn mark(&mut self, kind: StutterKind, app: String, now_ms: u64, dir: Option<&Path>) -> Result<StutterFile, u64> {
        self.cooldown.take(now_ms)?;
        let window = self.ring.window();
        let file = build(now_ms, kind, app, &window);
        if let Some(dir) = dir {
            if let Err(e) = save(dir, &file) {
                eprintln!("stutter {} not saved: {e}", file.id);
            }
            prune(dir, now_ms);
        }
        Ok(file)
    }
}

pub fn build(id: u64, kind: StutterKind, app: String, window: &[Sample]) -> StutterFile {
    let mut series = Series::default();
    for s in window {
        series.t.push(s.t);
        series.cpu.push(s.cpu_pct);
        series.dpc_pct.push(s.dpc_pct);
        series.hard_faults.push(s.hard_faults);
        series.gpu_clock_mhz.push(s.gpu_clock_mhz);
        series.gpu_temp_c.push(s.gpu_temp_c);
        series.throttle.push(s.gpu_slow);
    }
    StutterFile { id, t: id / 1_000, kind, app, window_s: window.len() as u32, suspects: suspects(window), series }
}

/// Written whole under a temporary name, then renamed, so the app never reads half a file.
fn save(dir: &Path, file: &StutterFile) -> std::io::Result<()> {
    let tmp = dir.join(format!("{}.tmp", file.id));
    std::fs::write(&tmp, serde_json::to_vec(file).unwrap_or_default())?;
    std::fs::rename(&tmp, dir.join(format!("{}.json", file.id)))
}

/// `<unix ms>.json` names only; anything else in the folder is left alone.
pub fn id_of(name: &str) -> Option<u64> {
    name.strip_suffix(".json").filter(|s| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()))?.parse().ok()
}

/// Old and surplus stutter files go, and any `<id>.tmp` a crash left (a save renames its own).
pub fn prune(dir: &Path, now_ms: u64) {
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    let names: Vec<String> = rd.filter_map(|e| e.ok()?.file_name().into_string().ok()).collect();
    for tmp in names.iter().filter(|n| n.strip_suffix(".tmp").is_some_and(|s| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()))) {
        let _ = std::fs::remove_file(dir.join(tmp));
    }
    let mut ids: Vec<u64> = names.iter().filter_map(|n| id_of(n)).collect();
    ids.sort_unstable_by(|a, b| b.cmp(a));
    let cutoff = now_ms.saturating_sub(KEEP_DAYS * 86_400_000);
    for (i, id) in ids.into_iter().enumerate() {
        if i >= KEEP_FILES || id < cutoff {
            let _ = std::fs::remove_file(dir.join(format!("{id}.json")));
        }
    }
}

/// Creates or adopts the stutters folder under the service's protected root.
pub fn open_dir() -> Result<PathBuf, String> {
    let root = crate::store::program_data()?.join("Supercharger");
    crate::store::secure_dir(&root, crate::store::DIR_SDDL)?;
    let dir = root.join("stutters");
    crate::store::secure_dir(&dir, STUTTERS_SDDL)?;
    Ok(dir)
}

#[cfg(test)]
#[path = "tests/stutter.rs"]
mod tests;
