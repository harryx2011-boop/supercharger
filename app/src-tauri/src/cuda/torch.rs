//! Does PyTorch see the GPU? (plan Q91). Runs the user's own Python (`python`, then the `py -3`
//! launcher) in isolated mode with one fixed script, no window, killed after 10 s. Only on
//! request (`probeTorch`), since importing torch takes seconds.

use serde_json::{json, Value};
use std::io::Read;
use std::os::windows::process::CommandExt;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

const TIMEOUT: Duration = Duration::from_secs(10);
const CREATE_NO_WINDOW: u32 = 0x0800_0000;
const SCRIPT: &str = r#"import json
try:
    import torch
except Exception:
    print(json.dumps({"found": False, "message": "PyTorch is not installed for this Python"}))
    raise SystemExit
ok = torch.cuda.is_available()
built = torch.version.cuda
msg = None if ok else ("PyTorch is a CPU-only build" if built is None else "PyTorch has CUDA " + built + " but sees no GPU")
print(json.dumps({"found": True, "version": torch.__version__, "cuda": built if ok else None, "message": msg}))
"#;

/// The script's last JSON line, keeping only the contract's fields.
pub fn parse(stdout: &str) -> Option<Value> {
    let line = stdout.lines().map(str::trim).rfind(|l| l.starts_with('{'))?;
    let v: Value = serde_json::from_str(line).ok()?;
    let mut out = json!({ "found": v["found"].as_bool()? });
    for k in ["version", "cuda", "message"] {
        if let Some(s) = v[k].as_str() {
            out[k] = s.into();
        }
    }
    Some(out)
}

/// Runs one interpreter; None when it cannot start or prints nothing usable (the Microsoft
/// Store alias for `python` prints nothing and exits 9009).
fn run(exe: &str, pre: &[&str]) -> Option<Value> {
    let mut child = Command::new(exe)
        .args(pre)
        .args(["-I", "-c", SCRIPT])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .creation_flags(CREATE_NO_WINDOW)
        .spawn()
        .ok()?;
    let mut out = child.stdout.take()?;
    let reader = std::thread::spawn(move || {
        let mut s = String::new();
        let _ = out.read_to_string(&mut s);
        s
    });
    let start = Instant::now();
    loop {
        if child.try_wait().ok()?.is_some() {
            break;
        }
        if start.elapsed() > TIMEOUT {
            let _ = child.kill();
            let _ = child.wait();
            return Some(json!({ "found": false, "message": "Python took more than 10 s to load PyTorch" }));
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    parse(&reader.join().ok()?)
}

pub fn probe() -> Value {
    run("python", &[]).or_else(|| run("py", &["-3"])).unwrap_or_else(|| json!({ "found": false, "message": "Python was not found" }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_last_json_line_wins_and_extra_fields_are_dropped() {
        let out = "warning: something\n{\"found\": true, \"version\": \"2.5.1+cu124\", \"cuda\": \"12.4\", \"message\": null, \"x\": 1}\r\n";
        assert_eq!(parse(out), Some(json!({ "found": true, "version": "2.5.1+cu124", "cuda": "12.4" })));
        let none = "{\"found\": false, \"message\": \"PyTorch is not installed for this Python\"}";
        assert_eq!(parse(none).unwrap()["found"], false);
        assert_eq!(parse(""), None);
        assert_eq!(parse("not json"), None);
        assert_eq!(parse("{\"version\": \"1\"}"), None, "found is required");
    }
}
