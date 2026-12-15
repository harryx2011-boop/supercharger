//! `service-set --set name=auto|delayed|manual|disabled[,name=…] --state name=running|stopped
//! --out <file>` and `service-undo --batch <id> --out <file>` (plan 2026-11-09-v0.3, goal 13, Q20).
//! Elevated only. Critical services are refused, and the undo record is written to
//! `%ProgramData%\Supercharge\undo\services` (Admins write, Users read) before anything changes.

pub mod batch;
pub mod catalog;
pub mod scm;

use std::os::windows::fs::MetadataExt;
use std::path::PathBuf;

use serde_json::Value;
use supercharge_tweaks::program_data;
use supercharge_tweaks::sys::is_elevated;

use super::gpu_tools::{finish, open_out};
use crate::args::flag;
use batch::failed;

const NEEDS_ADMIN: &str = "changing services needs administrator rights (the UAC prompt)";

/// `undo\services`, inside the undo folder the tweaks store creates or adopts with the R10 DACL,
/// so the new folder inherits Admins write, Users read.
fn undo_dir() -> Result<PathBuf, String> {
    supercharge_tweaks::undo::Store::open()?;
    let dir = program_data()?.join("Supercharger").join("undo").join("services");
    if let Err(e) = std::fs::create_dir(&dir).or_else(|e| if e.kind() == std::io::ErrorKind::AlreadyExists { Ok(()) } else { Err(e) }) {
        return Err(format!("create {}: {e}", dir.display()));
    }
    let meta = std::fs::symlink_metadata(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    if !meta.is_dir() || meta.file_attributes() & 0x400 != 0 {
        return Err(format!("{} is not a plain folder", dir.display()));
    }
    Ok(dir)
}

fn now() -> std::time::Duration {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default()
}

fn run(args: &[String], body: impl FnOnce() -> Value) -> i32 {
    let out = match open_out(args) {
        Ok(f) => f,
        Err(code) => return code,
    };
    finish(out, &if is_elevated() { body() } else { failed(NEEDS_ADMIN) })
}

pub fn set(args: &[String]) -> i32 {
    run(args, || {
        let wants = match batch::parse(args) {
            Ok(w) => w,
            Err(e) => return failed(e),
        };
        match undo_dir() {
            Ok(dir) => batch::apply(&mut scm::Windows, &dir, &wants, &format!("b{}", now().as_nanos()), now().as_secs()),
            Err(e) => failed(format!("{e}; nothing was changed")),
        }
    })
}

pub fn undo(args: &[String]) -> i32 {
    run(args, || {
        let Some(id) = flag(args, "--batch") else { return failed("--batch <id> is required") };
        match undo_dir() {
            Ok(dir) => batch::undo(&mut scm::Windows, &dir, id),
            Err(e) => failed(e),
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unelevated_runs_are_refused_before_touching_anything() {
        for (tool, args) in [(set as fn(&[String]) -> i32, "--set SysMain=manual"), (undo, "--batch b1")] {
            let out = std::env::temp_dir().join(format!("supercharge-service-set-{}-{}.json", std::process::id(), args.len()));
            let _ = std::fs::remove_file(&out);
            let mut argv: Vec<String> = args.split(' ').map(String::from).collect();
            argv.extend(["--out".into(), out.display().to_string()]);
            let code = tool(&argv);
            let v: Value = serde_json::from_str(&std::fs::read_to_string(&out).unwrap()).unwrap();
            std::fs::remove_file(&out).unwrap();
            assert_eq!((code, v["message"].as_str()), (1, Some(NEEDS_ADMIN)), "{args}");
        }
    }
}
