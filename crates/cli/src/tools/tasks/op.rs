//! The `task-set` request: typed flags, the path rules, backup file names and the fixed schtasks
//! argument arrays. Pure; nothing here runs a program.

use crate::args::flag;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Op {
    Run,
    End,
    Enable,
    Disable,
    Delete,
    Restore,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Req {
    pub op: Op,
    pub path: String,
    pub backup: Option<String>,
}

const MAX_PATH: usize = 260;
const MAX_NAME: usize = 200;
const CLEAN_MAX: usize = 80;

impl Op {
    fn parse(s: &str) -> Option<Op> {
        Some(match s {
            "run" => Op::Run,
            "end" => Op::End,
            "enable" => Op::Enable,
            "disable" => Op::Disable,
            "delete" => Op::Delete,
            "restore" => Op::Restore,
            _ => return None,
        })
    }
}

/// `--op run|end|enable|disable|delete|restore --path <\Folder\Task> [--backup <file>]`.
pub fn parse_args(args: &[String]) -> Result<Req, String> {
    let op = flag(args, "--op").ok_or("--op is required")?;
    let op = Op::parse(op).ok_or_else(|| format!("--op {op:?} is not run, end, enable, disable, delete or restore"))?;
    let path = flag(args, "--path").ok_or("--path is required")?;
    valid_path(path)?;
    let backup = flag(args, "--backup").map(str::to_string);
    match (&op, &backup) {
        (Op::Restore, None) => return Err("--backup <file> is required to restore".into()),
        (Op::Restore, Some(b)) if !plain_xml_name(b) => return Err(format!("--backup {b:?} is not a backup file name")),
        _ => {}
    }
    Ok(Req { op, path: path.to_string(), backup })
}

/// A task path as Task Scheduler writes it: a leading backslash, no empty or dot segments, none of
/// the characters a task name cannot hold, no control characters.
pub fn valid_path(p: &str) -> Result<(), String> {
    let bad = |why: &str| Err(format!("--path {p:?} {why}"));
    if !p.starts_with('\\') || p.len() > MAX_PATH {
        return bad("must start with a backslash and be at most 260 characters");
    }
    if p.chars().any(|c| c.is_control() || "\"*?<>|:/".contains(c)) {
        return bad("has a character a task name cannot hold");
    }
    if p[1..].split('\\').any(|s| s.is_empty() || s == "." || s == "..") {
        return bad("has an empty or dot folder name");
    }
    Ok(())
}

fn plain_xml_name(f: &str) -> bool {
    f.len() <= MAX_NAME && f.ends_with(".xml") && !f.contains("..") && f.chars().all(|c| c.is_ascii_alphanumeric() || "._-".contains(c))
}

fn fnv1a(s: &str) -> u32 {
    s.to_lowercase().bytes().fold(0x811c_9dc5, |h, b| (h ^ b as u32).wrapping_mul(0x0100_0193))
}

/// `<clean name>-<hash of the full path>-`: the part of a backup name that ties it to one task.
fn backup_prefix(path: &str) -> String {
    let clean: String = path.trim_start_matches('\\').chars().map(|c| if c.is_ascii_alphanumeric() || c == '-' { c } else { '_' }).take(CLEAN_MAX).collect();
    format!("{clean}-{:08x}-", fnv1a(path))
}

pub fn backup_name(path: &str, secs: u64) -> String {
    format!("{}{secs}.xml", backup_prefix(path))
}

/// True when `file` is a backup this tool made for exactly `path`.
pub fn backup_matches(path: &str, file: &str) -> bool {
    plain_xml_name(file)
        && file.strip_prefix(&backup_prefix(path)).and_then(|r| r.strip_suffix(".xml")).is_some_and(|secs| !secs.is_empty() && secs.bytes().all(|b| b.is_ascii_digit()))
}

/// The schtasks arguments for every op but restore, which has `restore_args`.
pub fn verb_args(op: Op, path: &str) -> Vec<String> {
    let v: &[&str] = match op {
        Op::Run => &["/run", "/tn", path],
        Op::End => &["/end", "/tn", path],
        Op::Enable => &["/change", "/tn", path, "/enable"],
        Op::Disable => &["/change", "/tn", path, "/disable"],
        Op::Delete => &["/delete", "/tn", path, "/f"],
        Op::Restore => &[],
    };
    v.iter().map(|s| s.to_string()).collect()
}

pub fn restore_args(path: &str, file: &std::path::Path) -> Vec<String> {
    vec!["/create".into(), "/tn".into(), path.into(), "/xml".into(), file.display().to_string()]
}

#[cfg(test)]
#[path = "tests/op.rs"]
mod tests;
