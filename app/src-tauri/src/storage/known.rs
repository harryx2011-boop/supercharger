//! Move a known folder (Downloads, Documents, Pictures, Videos, Music, Desktop) to another drive
//! and back (plan Q71). Windows is told first (SHSetKnownFolderPath) so new files land in the new
//! place, the move is recorded in `%LOCALAPPDATA%\Supercharge\moves.json`, then the contents
//! move. Move-back reads that record, so it works after a restart or a half-finished move.

use super::shell::{known_folder, move_contents, set_known_folder};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Component, Path, PathBuf};
use windows_sys::core::GUID;
use windows_sys::Win32::UI::Shell::{FOLDERID_Desktop, FOLDERID_Documents, FOLDERID_Downloads, FOLDERID_Music, FOLDERID_Pictures, FOLDERID_Videos};

pub const FOLDERS: &[(&str, GUID)] = &[
    ("downloads", FOLDERID_Downloads),
    ("documents", FOLDERID_Documents),
    ("pictures", FOLDERID_Pictures),
    ("videos", FOLDERID_Videos),
    ("music", FOLDERID_Music),
    ("desktop", FOLDERID_Desktop),
];

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub struct Move {
    pub from: String,
    pub to: String,
    /// Unix milliseconds.
    pub t: i64,
}

pub type Moves = BTreeMap<String, Move>;

fn guid(id: &str) -> Result<&'static GUID, String> {
    FOLDERS.iter().find(|(i, _)| *i == id).map(|(_, g)| g).ok_or_else(|| format!("unknown folder {id:?}"))
}

/// `a` is `b` or lies inside it (case-insensitive, as NTFS paths are).
pub(super) fn inside(a: &Path, b: &Path) -> bool {
    let (a, b) = (a.display().to_string().to_lowercase(), b.display().to_string().to_lowercase());
    let b = b.trim_end_matches('\\');
    a == b || a.starts_with(&format!("{b}\\"))
}

/// A target must be a local drive path below the drive root, outside the folder itself, outside
/// every other known folder and Windows, and either new or an empty folder.
pub fn validate_target(target: &Path, current: &Path, others: &[PathBuf]) -> Result<(), String> {
    let mut parts = target.components();
    let local = matches!(parts.next(), Some(Component::Prefix(x)) if matches!(x.kind(), std::path::Prefix::Disk(_))) && matches!(parts.next(), Some(Component::RootDir));
    if !local {
        return Err(format!("{} is not a local drive path", target.display()));
    }
    if parts.next().is_none() {
        return Err("pick a folder, not a drive root".into());
    }
    if inside(target, current) || inside(current, target) {
        return Err("the new place cannot be inside the folder itself, or hold it".into());
    }
    if others.iter().any(|o| inside(target, o) || inside(o, target)) {
        return Err("the new place is inside another known folder".into());
    }
    if supercharge_cli::tools::storage::junk::windows_dir().is_some_and(|w| inside(target, &w)) {
        return Err("the new place is inside Windows".into());
    }
    if target.exists() && (!target.is_dir() || std::fs::read_dir(target).map_or(true, |mut d| d.next().is_some())) {
        return Err("the new place must be a new or empty folder".into());
    }
    Ok(())
}

fn moves_file() -> Result<PathBuf, String> {
    crate::bench::data_file("moves.json")
}

fn load(path: &Path) -> Moves {
    crate::bench::load_json(path)
}

/// Every move on record, known folders and big folders alike (the Safety page, the big mover).
pub fn load_moves() -> Moves {
    moves_file().map(|f| load(&f)).unwrap_or_default()
}

pub fn save_moves(m: &Moves) -> Result<(), String> {
    crate::bench::save_json(&moves_file()?, m)
}

fn others(id: &str) -> Vec<PathBuf> {
    FOLDERS.iter().filter(|(i, _)| *i != id).filter_map(|(_, g)| known_folder(g)).collect()
}

/// Every known folder with its size and, when Supercharger moved it, where it came from.
pub fn list() -> Vec<serde_json::Value> {
    let moves = moves_file().map(|f| load(&f)).unwrap_or_default();
    FOLDERS
        .iter()
        .filter_map(|(id, g)| known_folder(g).map(|p| (id, p)))
        .map(|(id, p)| {
            let mut v = serde_json::json!({ "id": id, "path": p.display().to_string(), "bytes": super::walk::size(&p) });
            if let Some(m) = moves.get(*id) {
                v["movedFrom"] = m.from.clone().into();
            }
            v
        })
        .collect()
}

pub fn move_folder(id: &str, target: &Path) -> Result<(), String> {
    let g = guid(id)?;
    let file = moves_file()?;
    let mut moves = load(&file);
    if moves.contains_key(id) {
        return Err("this folder was already moved; move it back first".into());
    }
    let current = known_folder(g).ok_or("Windows did not say where this folder is")?;
    validate_target(target, &current, &others(id))?;
    std::fs::create_dir_all(target).map_err(|e| format!("cannot create {}: {e}", target.display()))?;
    set_known_folder(g, target)?;
    let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis() as i64);
    moves.insert(id.into(), Move { from: current.display().to_string(), to: target.display().to_string(), t });
    crate::bench::save_json(&file, &moves)?;
    move_contents(&current, target).map_err(|e| format!("the folder now opens at {}, but some files are still in {}: {e}", target.display(), current.display()))
}

pub fn move_back(id: &str) -> Result<(), String> {
    let g = guid(id)?;
    let file = moves_file()?;
    let mut moves = load(&file);
    let m = moves.get(id).cloned().ok_or("Supercharger did not move this folder")?;
    let (from, to) = (PathBuf::from(&m.from), PathBuf::from(&m.to));
    std::fs::create_dir_all(&from).map_err(|e| format!("cannot create {}: {e}", from.display()))?;
    set_known_folder(g, &from)?;
    move_contents(&to, &from)?;
    moves.remove(id);
    crate::bench::save_json(&file, &moves)?;
    let _ = std::fs::remove_dir(&to); // only when empty
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::storage::walk::tests::scratch;
    use std::fs;

    #[test]
    fn targets_outside_drive_roots_windows_and_other_folders_only() {
        let base = scratch("known");
        let current = base.join("Downloads");
        fs::create_dir_all(&current).unwrap();
        let docs = base.join("Documents");
        let others = [docs.clone()];
        let ok = |t: &Path| validate_target(t, &current, &others);
        assert!(ok(&base.join("NewHome")).is_ok(), "a new folder is fine");
        fs::create_dir_all(base.join("Empty")).unwrap();
        assert!(ok(&base.join("Empty")).is_ok(), "an empty folder is fine");
        fs::write(base.join("Busy.txt"), b"x").unwrap();
        assert!(ok(&base).unwrap_err().contains("inside"), "the parent holds the folder itself");
        fs::create_dir_all(base.join("Full")).unwrap();
        fs::write(base.join(r"Full\x.txt"), b"x").unwrap();
        assert!(ok(&base.join("Full")).unwrap_err().contains("empty"), "a folder with files is refused");
        assert!(ok(Path::new(r"D:\")).unwrap_err().contains("root"));
        assert!(ok(Path::new(r"\\server\share\x")).unwrap_err().contains("local"));
        assert!(ok(Path::new(r"relative\x")).unwrap_err().contains("local"));
        assert!(ok(&current.join("Inner")).unwrap_err().contains("inside"));
        assert!(ok(&docs.join("Sub")).unwrap_err().contains("another"));
        assert!(ok(Path::new(r"C:\Windows\Moved")).unwrap_err().contains("Windows"));
        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn move_records_round_trip_through_the_file() {
        let f = scratch("moves").join("moves.json");
        assert!(load(&f).is_empty(), "no file yet: no moves");
        let mut m = Moves::new();
        m.insert("downloads".into(), Move { from: r"C:\Users\h\Downloads".into(), to: r"D:\Downloads".into(), t: 1 });
        crate::bench::save_json(&f, &m).unwrap();
        assert_eq!(load(&f), m);
        let _ = fs::remove_dir_all(f.parent().unwrap());
    }
}
