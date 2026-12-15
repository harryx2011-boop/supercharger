//! Runs `supercharge-cli.exe` beside this program through UAC (ShellExecuteEx `runas`), waits,
//! and returns the JSON it wrote to `--out`. The app has its own copy in `apply.rs`; this one
//! serves supercharge-mcp. Declining the prompt answers "cancelled".

use std::path::PathBuf;

use serde_json::Value;
use windows_sys::Win32::Foundation::{CloseHandle, GetLastError, WAIT_OBJECT_0};
use windows_sys::Win32::System::Threading::{GetExitCodeProcess, WaitForSingleObject};
use windows_sys::Win32::UI::Shell::{ShellExecuteExW, SEE_MASK_NOCLOSEPROCESS, SEE_MASK_NO_CONSOLE, SHELLEXECUTEINFOW};

const ERROR_CANCELLED: u32 = 1223;
const SW_HIDE: i32 = 0;

/// Each argument in quotes; a quote inside one is refused, a trailing backslash doubled.
pub fn command_line(args: &[String]) -> Result<String, String> {
    if args.iter().any(|a| a.contains('"')) {
        return Err("an argument contains a quote".into());
    }
    Ok(args.iter().map(|a| if a.ends_with('\\') { format!("\"{a}\\\"") } else { format!("\"{a}\"") }).collect::<Vec<_>>().join(" "))
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}

fn run_elevated(exe: &str, params: &str, timeout_ms: u32) -> Result<u32, String> {
    let (verb, file, params) = (wide("runas"), wide(exe), wide(params));
    unsafe {
        let mut info: SHELLEXECUTEINFOW = std::mem::zeroed();
        info.cbSize = size_of::<SHELLEXECUTEINFOW>() as u32;
        info.fMask = SEE_MASK_NOCLOSEPROCESS | SEE_MASK_NO_CONSOLE;
        info.lpVerb = verb.as_ptr();
        info.lpFile = file.as_ptr();
        info.lpParameters = params.as_ptr();
        info.nShow = SW_HIDE;
        if ShellExecuteExW(&mut info) == 0 {
            let code = GetLastError();
            return Err(if code == ERROR_CANCELLED { "cancelled: Harry declined the Windows admin prompt".into() } else { format!("could not start supercharge-cli: OS error {code}") });
        }
        if info.hProcess.is_null() {
            return Err("supercharge-cli started without a process handle".into());
        }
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

fn temp_out() -> PathBuf {
    std::env::temp_dir().join(format!("supercharge-mcp-{}-{}.json", std::process::id(), super::time::now_ms()))
}

pub fn run_cli(mut args: Vec<String>, timeout_ms: u32) -> Result<Value, String> {
    let exe = crate::trust::cli_exe()?;
    let out = temp_out();
    args.extend(["--out".to_string(), out.display().to_string()]);
    let result = run_elevated(&exe.display().to_string(), &command_line(&args)?, timeout_ms).and_then(|code| {
        let body = std::fs::read_to_string(&out).map_err(|_| format!("supercharge-cli wrote no result (exit code {code})"))?;
        serde_json::from_str::<Value>(&body).ok().filter(Value::is_object).ok_or_else(|| "supercharge-cli wrote an unreadable result".to_string())
    });
    let _ = std::fs::remove_file(&out);
    result
}
