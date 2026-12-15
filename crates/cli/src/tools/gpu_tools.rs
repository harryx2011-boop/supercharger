//! GPU tools the app runs through UAC (plan Q49/Q92). `autotune --step 15 --max 300 --seconds 60
//! --progress <file> --out <file>` climbs the core offset through the service (it clamps and reads
//! back, R12), stresses each step, and keeps the last stable offset; on any error, a stop request
//! (`<progress>.stop` appears), a console close or a panic, it puts the starting offset back.

pub mod nvml;
pub mod stress;
pub mod tune;

use std::fs::File;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicI64, Ordering};
use std::time::Duration;

use serde_json::{json, Value};
use supercharge_core::protocol::{GpuState, Request, Response};

use crate::args::{self, flag};
use crate::{call, Server};

/// `SetGpu` through the service: the card's read-back state, or the plain-words failure (the
/// same text `set-gpu` shows, including the service's `detail`). All `None` writes nothing and
/// just reads the card back.
pub fn set_gpu(power_w: Option<u32>, core_mhz: Option<i32>) -> Result<GpuState, String> {
    match call(Server::Service, &Request::SetGpu { power_limit_w: power_w, core_offset_mhz: core_mhz, mem_offset_mhz: None }) {
        Ok(Response::Applied { gpu }) => Ok(gpu),
        other => {
            let v: Value = serde_json::from_str(&args::outcome(other)).unwrap_or_default();
            Err(v["message"].as_str().unwrap_or("the service gave no answer").to_string())
        }
    }
}

/// A typed flag inside `lo..=hi`.
pub(crate) fn bounded<T: std::str::FromStr + PartialOrd + std::fmt::Display + Copy>(args: &[String], name: &str, lo: T, hi: T) -> Result<T, String> {
    let v = flag(args, name).ok_or(format!("{name} is required"))?;
    match v.parse::<T>() {
        Ok(n) if n >= lo && n <= hi => Ok(n),
        _ => Err(format!("{name} must be a number from {lo} to {hi}, got {v:?}")),
    }
}

/// Opens `--out` fresh before anything changes, so a change never happens without a result file.
pub(crate) fn open_out(args: &[String]) -> Result<File, i32> {
    let out = flag(args, "--out").ok_or_else(|| {
        eprintln!("--out <file> is required");
        2
    })?;
    args::create_out(Path::new(out)).map_err(|e| {
        eprintln!("{e}");
        1
    })
}

/// Writes the result JSON to `out` and returns the exit code.
pub(crate) fn finish(mut out: File, v: &Value) -> i32 {
    let _ = out.write_all(v.to_string().as_bytes());
    println!("{v}");
    if v["ok"] == true { 0 } else { 1 }
}

static STOP: AtomicBool = AtomicBool::new(false);
static RESTORED: AtomicBool = AtomicBool::new(false);
/// The offset to put back on a panic; i64::MIN until the start is known.
static START: AtomicI64 = AtomicI64::new(i64::MIN);

/// Console close, logoff or shutdown: ask the loop to stop and give it a few seconds to restore.
unsafe extern "system" fn on_console_event(_event: u32) -> i32 {
    STOP.store(true, Ordering::SeqCst);
    for _ in 0..45 {
        if RESTORED.load(Ordering::SeqCst) {
            break;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    1
}

struct ServiceGpu {
    stop_file: PathBuf,
}

impl ServiceGpu {
    fn stopping(&self) -> bool {
        STOP.load(Ordering::SeqCst) || self.stop_file.exists()
    }
}

impl tune::Gpu for ServiceGpu {
    fn core_offset(&mut self) -> Result<i32, String> {
        let v = set_gpu(None, None)?.core_offset_mhz;
        START.store(i64::from(v), Ordering::SeqCst);
        Ok(v)
    }
    fn set_core(&mut self, mhz: i32) -> Result<i32, String> {
        set_gpu(None, Some(mhz)).map(|g| g.core_offset_mhz)
    }
    fn stress(&mut self, seconds: u32) -> Result<bool, String> {
        let end = stress::run(seconds, |_| !self.stopping())?;
        if end.stopped || self.stopping() {
            return Err("auto-tune was stopped".into());
        }
        Ok(end.stable)
    }
}

pub fn autotune(args: &[String]) -> i32 {
    let out = match open_out(args) {
        Ok(f) => f,
        Err(code) => return code,
    };
    let parsed = (|| {
        let step = bounded(args, "--step", 5i32, 100)?;
        let max = bounded(args, "--max", 0i32, 1000)?;
        let seconds = bounded(args, "--seconds", 10u32, 600)?;
        let progress = flag(args, "--progress").ok_or("--progress <file> is required")?;
        let file = args::create_out(Path::new(progress))?;
        Ok::<_, String>((step, max, seconds, file, PathBuf::from(format!("{progress}.stop"))))
    })();
    let (step, max, seconds, mut progress, stop_file) = match parsed {
        Ok(p) => p,
        Err(e) => return finish(out, &json!({ "ok": false, "message": e })),
    };
    unsafe { windows_sys::Win32::System::Console::SetConsoleCtrlHandler(Some(on_console_event), 1) };
    let hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let start = START.load(Ordering::SeqCst);
        if start != i64::MIN {
            let _ = set_gpu(None, Some(start as i32));
        }
        hook(info);
    }));

    let mut steps = vec![];
    let outcome = tune::run(&mut ServiceGpu { stop_file }, step, max, seconds, |s| {
        let line = json!({ "step": s.step, "offsetMhz": s.offset_mhz, "stable": s.stable, "done": false });
        let _ = writeln!(progress, "{line}");
        steps.push(line);
    });
    RESTORED.store(true, Ordering::SeqCst);
    let end = json!({ "done": true, "stable": outcome.ok, "bestOffsetMhz": outcome.best_mhz, "message": outcome.message });
    let _ = writeln!(progress, "{end}");
    finish(out, &json!({ "ok": outcome.ok, "message": outcome.message, "startOffsetMhz": outcome.start_mhz, "bestOffsetMhz": outcome.best_mhz, "steps": steps }))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn argv(s: &str) -> Vec<String> {
        s.split(' ').map(String::from).collect()
    }

    #[test]
    fn autotune_flags_are_bounded_numbers() {
        let a = argv("--step 15 --max 300 --seconds 60");
        assert_eq!(bounded(&a, "--step", 5i32, 100), Ok(15));
        assert_eq!(bounded(&a, "--seconds", 10u32, 600), Ok(60));
        assert!(bounded(&argv("--step 0"), "--step", 5i32, 100).is_err(), "a zero step would never climb");
        assert!(bounded(&argv("--max 5000"), "--max", 0i32, 1000).is_err());
        assert!(bounded(&argv("--step x"), "--step", 5i32, 100).is_err());
        assert!(bounded(&argv(""), "--step", 5i32, 100).is_err());
    }
}
