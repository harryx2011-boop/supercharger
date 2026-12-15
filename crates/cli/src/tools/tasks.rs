//! `task-set --op run|end|enable|disable|delete|restore --path <\Folder\Task> [--backup <file>]
//! --out <file>` (plan 2026-11-16-v0.4, Track B). Elevated only. The path must be in a fresh
//! listing, and a delete saves the task XML to `%ProgramData%\Supercharge\task-backups` first
//! (the folder sits under the Admins-only root, so a normal user cannot plant a backup).

pub mod apply;
pub mod op;
pub mod parse;
pub mod win;

use std::os::windows::fs::MetadataExt;
use std::path::PathBuf;

use supercharge_tweaks::program_data;
use supercharge_tweaks::sys::is_elevated;

use super::gpu_tools::{finish, open_out};
use apply::failed;

const NEEDS_ADMIN: &str = "changing scheduled tasks needs administrator rights (the UAC prompt)";
const BACKUP_DIR: &str = "task-backups";

fn backup_dir() -> Result<PathBuf, String> {
    supercharge_tweaks::undo::Store::open()?;
    let dir = program_data()?.join("Supercharger").join(BACKUP_DIR);
    match std::fs::create_dir(&dir) {
        Err(e) if e.kind() != std::io::ErrorKind::AlreadyExists => return Err(format!("create {}: {e}", dir.display())),
        _ => {}
    }
    let meta = std::fs::symlink_metadata(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    if !meta.is_dir() || meta.file_attributes() & 0x400 != 0 {
        return Err(format!("{} is not a plain folder", dir.display()));
    }
    Ok(dir)
}

fn now_secs() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_secs()
}

pub fn run(args: &[String]) -> i32 {
    let out = match open_out(args) {
        Ok(f) => f,
        Err(code) => return code,
    };
    let result = if !is_elevated() {
        failed(NEEDS_ADMIN)
    } else {
        match (op::parse_args(args), backup_dir()) {
            (Ok(req), Ok(dir)) => apply::apply(&mut win::Windows, &dir, &req, now_secs()),
            (Err(e), _) | (_, Err(e)) => failed(e),
        }
    };
    finish(out, &result)
}

#[cfg(test)]
#[path = "tasks/tests/run.rs"]
mod tests;
