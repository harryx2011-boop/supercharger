//! What each `task-set` op does, behind one seam (`Sched`) so tests never touch a real task.
//! Every op but restore needs the path in a fresh listing; delete saves the task XML first.

use std::fs::OpenOptions;
use std::io::Write;
use std::path::Path;

use serde_json::{json, Value};

use super::op::{backup_matches, backup_name, restore_args, verb_args, Op, Req};
use super::parse::Task;

pub trait Sched {
    fn list(&mut self) -> Result<Vec<Task>, String>;
    /// The task's definition as XML text.
    fn export(&mut self, path: &str) -> Result<String, String>;
    /// One fixed schtasks verb.
    fn run(&mut self, args: &[String]) -> Result<(), String>;
}

pub fn failed(message: impl Into<String>) -> Value {
    json!({ "ok": false, "message": message.into() })
}

pub fn apply(s: &mut impl Sched, dir: &Path, req: &Req, secs: u64) -> Value {
    go(s, dir, req, secs).unwrap_or_else(failed)
}

fn go(s: &mut impl Sched, dir: &Path, req: &Req, secs: u64) -> Result<Value, String> {
    let listed = s.list()?.into_iter().map(|t| t.path).find(|p| p.eq_ignore_ascii_case(&req.path));
    if req.op == Op::Restore {
        return match listed {
            Some(p) => Err(format!("{p} exists already; nothing was restored")),
            None => restore(s, dir, req),
        };
    }
    let path = listed.ok_or_else(|| format!("{} is not a scheduled task on this PC; nothing was changed", req.path))?;
    if req.op == Op::Delete {
        return delete(s, dir, &path, secs);
    }
    s.run(&verb_args(req.op, &path))?;
    let done = match req.op {
        Op::Run => "Started",
        Op::End => "Stopped",
        Op::Enable => "Enabled",
        _ => "Disabled",
    };
    Ok(json!({ "ok": true, "message": format!("{done} {path}."), "path": path }))
}

fn utf16le(xml: &str) -> Vec<u8> {
    [0xfeffu16].into_iter().chain(xml.encode_utf16()).flat_map(u16::to_le_bytes).collect()
}

fn delete(s: &mut impl Sched, dir: &Path, path: &str, secs: u64) -> Result<Value, String> {
    let stop = |why: String| format!("could not save a backup of {path} ({why}); nothing was deleted");
    let xml = s.export(path).map_err(stop)?;
    if !xml.trim_start().starts_with('<') || !xml.contains("<Task") {
        return Err(stop("Windows did not return the task definition".into()));
    }
    let name = backup_name(path, secs);
    let file = dir.join(&name);
    let wrote = OpenOptions::new().write(true).create_new(true).open(&file).and_then(|mut f| f.write_all(&utf16le(&xml)).and_then(|_| f.sync_all()));
    if let Err(e) = wrote {
        let _ = std::fs::remove_file(&file);
        return Err(stop(e.to_string()));
    }
    if let Err(e) = s.run(&verb_args(Op::Delete, path)) {
        let still_listed = s.list().is_ok_and(|l| l.iter().any(|t| t.path.eq_ignore_ascii_case(path)));
        if !still_listed {
            return Err(format!("{e}; the backup {name} is kept so the task can be restored"));
        }
        let _ = std::fs::remove_file(&file);
        return Err(e);
    }
    Ok(json!({ "ok": true, "message": format!("Deleted {path}. Its definition is saved so it can be restored."), "path": path, "backup": name }))
}

fn restore(s: &mut impl Sched, dir: &Path, req: &Req) -> Result<Value, String> {
    let name = req.backup.as_deref().ok_or("--backup is required to restore")?;
    if !backup_matches(&req.path, name) {
        return Err(format!("{name} is not a backup of {}", req.path));
    }
    let file = dir.join(name);
    if !std::fs::symlink_metadata(&file).is_ok_and(|m| m.is_file()) {
        return Err(format!("the backup {name} is missing"));
    }
    s.run(&restore_args(&req.path, &file))?;
    Ok(json!({ "ok": true, "message": format!("Restored {}.", req.path), "path": req.path }))
}

#[cfg(test)]
#[path = "tests/apply.rs"]
mod tests;
