//! Elevated storage tools (plan 2026-11-07-lively Q71): `clean-junk --ids a,b` cleans admin junk
//! ids from the fixed catalog (paths resolved in `junk`, never from the caller), and
//! `compactos --on|--off` runs the system's own `compact.exe /CompactOs`. Both write
//! `{ok, ...}` to `--out`.

pub mod junk;

use super::gpu_tools::open_out;
use crate::args::flag;
use serde_json::{json, Value};
use std::io::Write;

/// Runs one tool body and writes its JSON (or `{ok:false, message}`) to `--out`. `--out` is
/// created first, so the work never runs without a place for its report.
fn tool(args: &[String], body: impl FnOnce(&[String]) -> Result<Value, String>) -> i32 {
    let mut out = match open_out(args) {
        Ok(f) => f,
        Err(code) => return code,
    };
    let (value, code) = match body(args) {
        Ok(v) => (v, 0),
        Err(message) => (json!({ "ok": false, "message": message }), 1),
    };
    match out.write_all(value.to_string().as_bytes()) {
        Ok(()) => code,
        Err(e) => {
            eprintln!("cannot write the result file: {e}");
            1
        }
    }
}

pub fn clean_junk(args: &[String]) -> i32 {
    tool(args, |a| {
        let ids = junk::parse_admin_ids(flag(a, "--ids").unwrap_or(""))?;
        let freed: u64 = ids.iter().map(|j| junk::clean(j)).sum();
        Ok(json!({ "ok": true, "freedBytes": freed, "failed": [] }))
    })
}

/// `always` for `--on`, `never` for `--off`; exactly one of them.
fn compactos_mode(args: &[String]) -> Result<&'static str, String> {
    match (args.iter().any(|a| a == "--on"), args.iter().any(|a| a == "--off")) {
        (true, false) => Ok("always"),
        (false, true) => Ok("never"),
        _ => Err("compactos needs exactly one of --on or --off".into()),
    }
}

pub fn compactos(args: &[String]) -> i32 {
    tool(args, |a| {
        let mode = compactos_mode(a)?;
        let exe = junk::windows_dir().ok_or("cannot find the Windows folder")?.join(r"System32\compact.exe");
        let out = std::process::Command::new(exe).arg(format!("/CompactOs:{mode}")).output().map_err(|e| format!("cannot run compact.exe: {e}"))?;
        let text = String::from_utf8_lossy(&out.stdout);
        let last = text.lines().map(str::trim).rfind(|l| !l.is_empty()).unwrap_or("").to_string();
        Ok(json!({ "ok": out.status.success(), "message": last }))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn argv(s: &str) -> Vec<String> {
        s.split(' ').map(String::from).collect()
    }

    #[test]
    fn compactos_takes_exactly_one_direction() {
        assert_eq!(compactos_mode(&argv("--on --out x")), Ok("always"));
        assert_eq!(compactos_mode(&argv("--off")), Ok("never"));
        assert!(compactos_mode(&argv("--on --off")).is_err() && compactos_mode(&argv("--out x")).is_err());
    }

    #[test]
    fn a_result_file_that_cannot_be_made_stops_the_work_before_it_starts() {
        // audit supercharge-security-6: clean-junk and compactos did their work, then failed to
        // create --out, so the change happened with no report.
        let out = std::env::temp_dir().join(format!("sc-storage-out-first-{}.json", std::process::id()));
        std::fs::write(&out, b"already here").unwrap();
        let ran = std::sync::atomic::AtomicBool::new(false);
        let code = tool(&argv(&format!("--out {}", out.display())), |_| {
            ran.store(true, std::sync::atomic::Ordering::SeqCst);
            Ok(json!({ "ok": true }))
        });
        let kept = std::fs::read_to_string(&out).unwrap();
        let _ = std::fs::remove_file(&out);
        assert!(!ran.load(std::sync::atomic::Ordering::SeqCst), "the body ran although --out could not be created");
        assert_eq!(code, 1);
        assert_eq!(kept, "already here", "the existing file is left alone");
    }

    #[test]
    fn clean_junk_refuses_user_ids_and_writes_why() {
        let out = std::env::temp_dir().join(format!("sc-clean-junk-{}.json", std::process::id()));
        let _ = std::fs::remove_file(&out);
        let code = clean_junk(&argv(&format!("--ids user_temp --out {}", out.display())));
        let body: Value = serde_json::from_str(&std::fs::read_to_string(&out).unwrap()).unwrap();
        let _ = std::fs::remove_file(&out);
        assert_eq!(code, 1);
        assert_eq!(body["ok"], false);
        assert!(body["message"].as_str().unwrap().contains("app"));
        assert_eq!(clean_junk(&argv("--ids windows_temp")), 2, "no --out, nothing runs");
    }
}
