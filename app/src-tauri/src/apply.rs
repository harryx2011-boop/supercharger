//! GPU writes from the GPU tab (spec F9). The service only takes writes from High-integrity
//! clients (threat model R12), so the app runs `supercharge-cli` elevated through UAC, waits for
//! it, and relays the result file the CLI writes. The app itself never touches the GPU.

use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};
use supercharge_core::protocol::GpuState;
use windows_sys::Win32::Foundation::{CloseHandle, GetLastError, WAIT_OBJECT_0};
use windows_sys::Win32::System::Threading::{GetExitCodeProcess, WaitForSingleObject};
use windows_sys::Win32::UI::Shell::{ShellExecuteExW, SEE_MASK_NOCLOSEPROCESS, SEE_MASK_NO_CONSOLE, SHELLEXECUTEINFOW};
use windows_sys::Win32::UI::WindowsAndMessaging::SW_HIDE;

const ERROR_CANCELLED: u32 = 1223;
/// A GPU write takes seconds; past this the CLI is treated as hung (it keeps running elevated).
const CLI_TIMEOUT_MS: u32 = 120_000;

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct FanPt {
    temp_c: u8,
    speed_pct: u8,
}

#[derive(Debug, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", rename_all_fields = "camelCase", deny_unknown_fields)]
pub enum Action {
    SetGpu { power_limit_w: Option<u32>, core_offset_mhz: Option<i32>, mem_offset_mhz: Option<i32> },
    SetFan { points: Vec<FanPt> },
    SetCurve { deltas: Vec<(u32, i32)> },
    Reset,
}

/// `{ok:true, gpu}` or `{ok:false, message}`, the same shape the CLI writes.
#[derive(Debug, Serialize, Deserialize)]
pub struct Outcome {
    pub ok: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub gpu: Option<GpuState>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub message: Option<String>,
}

fn failed(message: impl Into<String>) -> Outcome {
    Outcome { ok: false, gpu: None, message: Some(message.into()) }
}

/// CLI arguments for one action. Curve deltas go on the command line, not through a temp file a
/// same-user process could rewrite before the elevated CLI reads it.
fn args(action: &Action, out: &Path) -> Vec<String> {
    let mut a: Vec<String> = match action {
        Action::SetGpu { power_limit_w, core_offset_mhz, mem_offset_mhz } => {
            let mut a = vec!["set-gpu".to_string()];
            for (flag, v) in [("--power", power_limit_w.map(|v| v.to_string())), ("--core", core_offset_mhz.map(|v| v.to_string())), ("--mem", mem_offset_mhz.map(|v| v.to_string()))] {
                if let Some(v) = v {
                    a.extend([flag.to_string(), v]);
                }
            }
            a
        }
        Action::SetFan { points } => {
            let joined = points.iter().map(|p| format!("{}:{}", p.temp_c, p.speed_pct)).collect::<Vec<_>>().join(",");
            vec!["set-fan".into(), "--points".into(), joined]
        }
        Action::SetCurve { deltas } => {
            let joined = deltas.iter().map(|(uv, khz)| format!("{uv}:{khz}")).collect::<Vec<_>>().join(",");
            vec!["set-curve".into(), "--deltas".into(), joined]
        }
        Action::Reset => vec!["reset-gpu".into()],
    };
    a.extend(["--out".to_string(), out.display().to_string()]);
    a
}

/// Joins arguments with the quoting `CommandLineToArgvW` (and Rust's arg parser) undo.
fn command_line(args: &[String]) -> String {
    let quote = |a: &String| {
        if !a.is_empty() && !a.contains([' ', '\t', '"']) {
            return a.clone();
        }
        let mut q = String::from("\"");
        let mut slashes = 0;
        for c in a.chars() {
            match c {
                '\u{5c}' => slashes += 1,
                '"' => {
                    q.push_str(&"\\".repeat(slashes * 2 + 1));
                    slashes = 0;
                }
                _ => {
                    q.push_str(&"\\".repeat(slashes));
                    slashes = 0;
                }
            }
            if c != '\u{5c}' {
                q.push(c);
            }
        }
        q.push_str(&"\\".repeat(slashes * 2));
        q.push('"');
        q
    };
    args.iter().map(quote).collect::<Vec<_>>().join(" ")
}

/// Accepts only a well-formed result: ok with a GPU state, or not ok with a message.
fn parse_out(body: &str) -> Outcome {
    match serde_json::from_str::<Outcome>(body) {
        Ok(o) if o.ok && o.gpu.is_some() => Outcome { message: None, ..o },
        Ok(o) if !o.ok && o.message.is_some() => Outcome { gpu: None, ..o },
        _ => failed("supercharge-cli wrote an unreadable result"),
    }
}

fn launch_error(code: u32) -> String {
    if code == ERROR_CANCELLED { "cancelled".into() } else { format!("could not start supercharge-cli: OS error {code}") }
}

/// The folder with every link and short name resolved, as the elevated CLI compares it (audit supercharge-security-6).
fn final_dir(dir: &Path) -> PathBuf {
    std::fs::canonicalize(dir).unwrap_or_else(|_| dir.to_path_buf())
}

/// A fresh path under the user's temp folder.
fn temp_file(tag: &str) -> PathBuf {
    static SEQ: AtomicU32 = AtomicU32::new(0);
    let nanos = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_nanos());
    final_dir(&std::env::temp_dir()).join(format!("supercharge-{}-{nanos}-{}-{tag}.json", std::process::id(), SEQ.fetch_add(1, Ordering::Relaxed)))
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}

/// Runs the elevated CLI and blocks until it exits (or `timeout_ms`); returns its exit code.
fn run_elevated(exe: &Path, params: &str, timeout_ms: u32) -> Result<u32, String> {
    let (verb, file, params) = (wide("runas"), wide(&exe.display().to_string()), wide(params));
    unsafe {
        let mut info: SHELLEXECUTEINFOW = std::mem::zeroed();
        info.cbSize = size_of::<SHELLEXECUTEINFOW>() as u32;
        info.fMask = SEE_MASK_NOCLOSEPROCESS | SEE_MASK_NO_CONSOLE;
        info.lpVerb = verb.as_ptr();
        info.lpFile = file.as_ptr();
        info.lpParameters = params.as_ptr();
        info.nShow = SW_HIDE;
        if ShellExecuteExW(&mut info) == 0 {
            return Err(launch_error(GetLastError()));
        }
        if info.hProcess.is_null() {
            return Err("supercharge-cli started without a process handle".into());
        }
        // The UAC prompt is answered before ShellExecuteExW returns, so this bounds only the CLI's own run.
        let waited = WaitForSingleObject(info.hProcess, timeout_ms);
        let mut code = 0;
        GetExitCodeProcess(info.hProcess, &mut code);
        CloseHandle(info.hProcess);
        if waited != WAIT_OBJECT_0 {
            return Err(format!("supercharge-cli did not finish within {} s", timeout_ms / 1000));
        }
        Ok(code)
    }
}

/// `supercharge-cli.exe` beside the running app (in dev: `target\debug`); a release build starts it as administrator only from the install folder.
fn cli_exe() -> Result<PathBuf, String> {
    supercharge_cli::trust::cli_exe()
}

fn with_out(mut args: Vec<String>, out: &Path) -> Vec<String> {
    args.push("--out".into());
    args.push(out.display().to_string());
    args
}

/// A tool's result file: one JSON object, nothing else.
fn parse_json(body: &str) -> Result<serde_json::Value, String> {
    match serde_json::from_str::<serde_json::Value>(body) {
        Ok(v) if v.is_object() => Ok(v),
        _ => Err("supercharge-cli wrote an unreadable result".into()),
    }
}

/// Any elevated CLI tool (plan 2026-11-07-lively: tweaks, levels, processes, storage, auto-tune):
/// appends `--out`, runs it through UAC, waits up to `timeout_ms`, returns the JSON it wrote.
/// "cancelled" when the UAC prompt is declined.
pub fn run_cli_elevated(args: Vec<String>, timeout_ms: u32) -> Result<serde_json::Value, String> {
    let exe = cli_exe()?;
    let out = temp_file("tool");
    let params = command_line(&with_out(args, &out));
    let result = run_elevated(&exe, &params, timeout_ms).and_then(|code| {
        std::fs::read_to_string(&out).map_err(|_| format!("supercharge-cli wrote no result (exit code {code})")).and_then(|b| parse_json(&b))
    });
    let _ = std::fs::remove_file(&out);
    result
}

pub fn apply(action: Action) -> Outcome {
    let exe = match cli_exe() {
        Ok(exe) => exe,
        Err(message) => return failed(message),
    };
    let out = temp_file("out");
    let params = command_line(&args(&action, &out));
    let result = match run_elevated(&exe, &params, CLI_TIMEOUT_MS) {
        Err(message) => failed(message),
        Ok(code) => match std::fs::read_to_string(&out) {
            Ok(body) => parse_out(&body),
            Err(_) => failed(format!("supercharge-cli wrote no result (exit code {code})")),
        },
    };
    let _ = std::fs::remove_file(&out);
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    fn action(json: &str) -> Action {
        serde_json::from_str(json).unwrap()
    }

    #[test]
    fn f9_set_gpu_passes_only_the_given_values() {
        let a = action(r#"{"kind":"set_gpu","powerLimitW":200,"memOffsetMhz":-50}"#);
        assert_eq!(args(&a, Path::new(r"C:\t\o.json")), ["set-gpu", "--power", "200", "--mem", "-50", "--out", r"C:\t\o.json"]);
    }

    #[test]
    fn f9_fan_points_join_and_empty_means_auto() {
        let a = action(r#"{"kind":"set_fan","points":[{"tempC":40,"speedPct":30},{"tempC":80,"speedPct":90}]}"#);
        assert_eq!(args(&a, Path::new("o")), ["set-fan", "--points", "40:30,80:90", "--out", "o"]);
        let auto = action(r#"{"kind":"set_fan","points":[]}"#);
        assert_eq!(args(&auto, Path::new("o"))[2], "");
    }

    #[test]
    fn f9_curve_and_reset_args() {
        let c = action(r#"{"kind":"set_curve","deltas":[[700000,-15000],[712500,30000]]}"#);
        assert_eq!(args(&c, Path::new("o")), ["set-curve", "--deltas", "700000:-15000,712500:30000", "--out", "o"]);
        assert_eq!(args(&action(r#"{"kind":"reset"}"#), Path::new("o")), ["reset-gpu", "--out", "o"]);
    }

    #[test]
    fn f9_command_line_quotes_spaces_empties_and_backslashes() {
        let line = command_line(&["set-fan".into(), "--points".into(), "".into(), "--out".into(), r"C:\a b\o.json".into(), r#"x"y\"#.into()]);
        assert_eq!(line, r#"set-fan --points "" --out "C:\a b\o.json" "x\"y\\""#);
    }

    #[test]
    fn f9_out_file_parses_ok_and_error_and_rejects_junk() {
        let ok = parse_out(r#"{"ok":true,"gpu":{"power_limit_w":200,"core_offset_mhz":105,"mem_offset_mhz":0,"fan_auto":true,"curve_deltas":3}}"#);
        assert!(ok.ok && ok.gpu.as_ref().unwrap().core_offset_mhz == 105 && ok.message.is_none());
        assert_eq!(
            serde_json::to_string(&ok).unwrap(),
            r#"{"ok":true,"gpu":{"power_limit_w":200,"core_offset_mhz":105,"mem_offset_mhz":0,"fan_auto":true,"curve_deltas":3}}"#
        );
        let err = parse_out(r#"{"ok":false,"message":"no gpu"}"#);
        assert_eq!(serde_json::to_string(&err).unwrap(), r#"{"ok":false,"message":"no gpu"}"#);
        for junk in ["", "{}", r#"{"ok":true}"#, r#"{"ok":false}"#] {
            let r = parse_out(junk);
            assert!(!r.ok && r.message.is_some(), "{junk:?}");
        }
    }

    #[test]
    fn any_tool_gets_out_appended_and_only_a_json_object_back() {
        let out = Path::new(r"C:\t\o.json");
        assert_eq!(with_out(vec!["apply-tweaks".into(), "--on".into(), "a".into()], out), ["apply-tweaks", "--on", "a", "--out", r"C:\t\o.json"]);
        assert_eq!(parse_json(r#"{"ok":true,"applied":["a"]}"#).unwrap()["applied"][0], "a");
        for junk in ["", "[]", "not json", "42"] {
            assert!(parse_json(junk).is_err(), "{junk:?}");
        }
    }

    #[test]
    fn an_out_file_folder_is_named_by_its_final_path_so_the_elevated_cli_sees_no_link() {
        let root = std::env::temp_dir().join(format!("supercharge-apply-junction-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let (real, link) = (root.join("real"), root.join("link"));
        std::fs::create_dir_all(&real).unwrap();
        let made = std::process::Command::new("cmd").args(["/C", "mklink", "/J"]).arg(&link).arg(&real).output();
        if !made.is_ok_and(|o| o.status.success()) {
            eprintln!("skipped: a junction could not be made here");
            std::fs::remove_dir_all(&root).unwrap();
            return;
        }
        let (via_link, direct) = (final_dir(&link), final_dir(&real));
        assert_eq!(via_link, direct, "the junction is followed");
        assert_ne!(via_link, link);
        std::fs::remove_dir(&link).unwrap();
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn f9_uac_declined_maps_to_cancelled() {
        assert_eq!(launch_error(1223), "cancelled");
        assert!(launch_error(2).contains("supercharge-cli"));
    }
}
