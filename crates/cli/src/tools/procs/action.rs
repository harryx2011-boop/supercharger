//! What the Task Manager can do to one process (plan Q77): end, priority, CPU cores, trim, open
//! file location. The same code runs unelevated in the app and elevated in `supercharge-cli proc`.
//! The caller names a pid only; which program it is comes from the process image, read here.

use serde_json::{json, Value};
use windows_sys::Wdk::System::Threading::{NtQueryInformationProcess, ProcessBreakOnTermination};
use windows_sys::Win32::Foundation::{CloseHandle, GetLastError, HANDLE};
use windows_sys::Win32::Security::{GetTokenInformation, TokenElevation, TOKEN_ELEVATION, TOKEN_QUERY};
use windows_sys::Win32::System::ProcessStatus::K32EmptyWorkingSet;
use windows_sys::Win32::System::Threading::{
    GetPriorityClass, GetProcessAffinityMask, OpenProcess, OpenProcessToken, QueryFullProcessImageNameW, SetPriorityClass,
    SetProcessAffinityMask, TerminateProcess, PROCESS_QUERY_INFORMATION, PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_SET_INFORMATION,
    PROCESS_SET_QUOTA, PROCESS_TERMINATE,
};

const ERROR_ACCESS_DENIED: u32 = 5;
const REFUSED: &str = "Windows needs this process; Supercharger will not end it or move its cores";

/// Images that keep Windows (or Supercharger's own service) alive. End and affinity refuse them.
const CRITICAL: &[&str] = &["system", "csrss.exe", "wininit.exe", "winlogon.exe", "smss.exe", "services.exe", "lsass.exe", "supercharge-service.exe"];

/// (name, priority class). Realtime is left out on purpose: it can starve input and the disk.
const PRIORITIES: &[(&str, u32)] = &[("idle", 0x40), ("below_normal", 0x4000), ("normal", 0x20), ("above_normal", 0x8000), ("high", 0x80)];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    End,
    /// A priority class from `PRIORITIES`.
    Priority(u32),
    /// A non-zero mask of logical cores.
    Affinity(u64),
    Trim,
    OpenLocation,
}

/// `{ok, message?, needsAdmin?}`, the contract shape of `proc_action` and `startup_toggle`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Outcome {
    pub ok: bool,
    pub message: Option<String>,
    pub needs_admin: bool,
}

impl Outcome {
    pub fn done() -> Self {
        Self { ok: true, message: None, needs_admin: false }
    }
    pub fn failed(message: impl Into<String>) -> Self {
        Self { ok: false, message: Some(message.into()), needs_admin: false }
    }
    pub fn needs_admin() -> Self {
        Self { ok: false, message: Some("this needs administrator rights".into()), needs_admin: true }
    }
    pub fn to_json(&self) -> Value {
        let mut v = json!({ "ok": self.ok });
        if let Some(m) = &self.message {
            v["message"] = json!(m);
        }
        if self.needs_admin {
            v["needsAdmin"] = json!(true);
        }
        v
    }
}

impl Action {
    /// From the contract's `action`, `priority?` and `affinity?` (app) or the CLI flags.
    pub fn parse(action: &str, priority: Option<&str>, affinity: Option<u64>) -> Result<Self, String> {
        match action {
            "end" => Ok(Action::End),
            "trim" => Ok(Action::Trim),
            "open_location" => Ok(Action::OpenLocation),
            "priority" => {
                let p = priority.ok_or("priority needs a priority")?;
                PRIORITIES.iter().find(|(n, _)| *n == p).map(|&(_, c)| Action::Priority(c)).ok_or_else(|| format!("unknown priority {p:?}"))
            }
            "affinity" => match affinity {
                Some(0) | None => Err("affinity needs a non-zero core mask".into()),
                Some(m) => Ok(Action::Affinity(m)),
            },
            other => Err(format!("unknown action {other:?}")),
        }
    }

    /// The elevated CLI's arguments (before `--out`); `None` for open_location, which never needs admin.
    pub fn cli_args(&self, pid: u32) -> Option<Vec<String>> {
        let mut a = vec!["proc".to_string(), "--pid".into(), pid.to_string(), "--action".into()];
        match *self {
            Action::End => a.push("end".into()),
            Action::Trim => a.push("trim".into()),
            Action::Priority(c) => a.extend(["priority".into(), "--priority".into(), priority_name(c)?.into()]),
            Action::Affinity(m) => a.extend(["affinity".into(), "--affinity".into(), m.to_string()]),
            Action::OpenLocation => return None,
        }
        Some(a)
    }
}

/// The contract name of a priority class; "realtime" is shown but never set.
pub fn priority_name(class: u32) -> Option<&'static str> {
    PRIORITIES.iter().find(|(_, c)| *c == class).map(|(n, _)| *n).or((class == 0x100).then_some("realtime"))
}

/// pid 0 (Idle) and 4 (System) have no image; an unreadable image is refused, not guessed;
/// everything else is judged by its file name.
pub fn is_critical(pid: u32, image: Option<&str>) -> bool {
    if pid <= 4 {
        return true;
    }
    let Some(image) = image else { return true };
    let file = image.rsplit(['\\', '/']).next().unwrap_or(image).to_ascii_lowercase();
    CRITICAL.contains(&file.as_str())
}

struct Handle(HANDLE);

impl Drop for Handle {
    fn drop(&mut self) {
        unsafe { CloseHandle(self.0) };
    }
}

fn denied_or(what: impl FnOnce(u32) -> Outcome) -> Outcome {
    match unsafe { GetLastError() } {
        ERROR_ACCESS_DENIED => Outcome::needs_admin(),
        code => what(code),
    }
}

fn open(pid: u32, rights: u32) -> Result<Handle, Outcome> {
    let h = unsafe { OpenProcess(rights, 0, pid) };
    if h.is_null() {
        return Err(denied_or(|_| Outcome::failed("that process has ended")));
    }
    Ok(Handle(h))
}

fn image_of(h: &Handle) -> Option<String> {
    let mut buf = [0u16; 1024];
    let mut len = buf.len() as u32;
    (unsafe { QueryFullProcessImageNameW(h.0, 0, buf.as_mut_ptr(), &mut len) } != 0).then(|| String::from_utf16_lossy(&buf[..len as usize]))
}

/// The full path of a process's program, read from the process itself.
pub fn image(pid: u32) -> Option<String> {
    open(pid, PROCESS_QUERY_LIMITED_INFORMATION).ok().as_ref().and_then(image_of)
}

/// Whether a pid still runs the program the list showed. An empty `expect` (the list could not
/// read a path) or an image unreadable here gives nothing to compare, so it passes.
pub fn same_program(image: Option<&str>, expect: &str) -> bool {
    expect.is_empty() || image.is_none_or(|i| i.eq_ignore_ascii_case(expect))
}

/// The flag Windows sets on processes whose end bugchecks the PC (what Task Manager checks).
fn critical_flag(h: &Handle) -> Option<bool> {
    let mut flag = 0u32;
    let status = unsafe {
        NtQueryInformationProcess(h.0, ProcessBreakOnTermination, (&mut flag as *mut u32).cast(), size_of::<u32>() as u32, std::ptr::null_mut())
    };
    (status == 0).then_some(flag != 0)
}

pub fn breaks_on_termination(pid: u32) -> Option<bool> {
    open(pid, PROCESS_QUERY_INFORMATION).ok().as_ref().and_then(critical_flag)
}

/// What the list shows per process. A process this user cannot query (SYSTEM, protected) counts
/// as elevated: changing it needs admin either way.
pub struct Info {
    pub priority: Option<&'static str>,
    pub affinity: Option<u64>,
    pub elevated: bool,
}

pub fn info(pid: u32) -> Info {
    let Ok(h) = open(pid, PROCESS_QUERY_LIMITED_INFORMATION) else { return Info { priority: None, affinity: None, elevated: true } };
    unsafe {
        let priority = priority_name(GetPriorityClass(h.0));
        let (mut mask, mut sys) = (0usize, 0usize);
        let affinity = (GetProcessAffinityMask(h.0, &mut mask, &mut sys) != 0).then_some(mask as u64);
        let mut token = std::ptr::null_mut();
        let elevated = OpenProcessToken(h.0, TOKEN_QUERY, &mut token) == 0 || {
            let token = Handle(token);
            let mut e = TOKEN_ELEVATION { TokenIsElevated: 0 };
            let mut len = 0;
            GetTokenInformation(token.0, TokenElevation, (&mut e as *mut TOKEN_ELEVATION).cast(), size_of::<TOKEN_ELEVATION>() as u32, &mut len) == 0
                || e.TokenIsElevated != 0
        };
        Info { priority, affinity, elevated }
    }
}

fn os_failed(what: &str) -> Outcome {
    denied_or(|code| Outcome::failed(format!("{what} failed (OS error {code})")))
}

/// Runs one action with this process's rights. Access denied comes back as `needsAdmin`.
pub fn apply(pid: u32, action: Action) -> Outcome {
    let guarded = matches!(action, Action::End | Action::Affinity(_));
    if guarded && pid <= 4 {
        return Outcome::failed(REFUSED);
    }
    let rights = match action {
        Action::End => PROCESS_TERMINATE | PROCESS_QUERY_INFORMATION,
        Action::Priority(_) => PROCESS_SET_INFORMATION | PROCESS_QUERY_LIMITED_INFORMATION,
        Action::Affinity(_) => PROCESS_SET_INFORMATION | PROCESS_QUERY_INFORMATION,
        Action::Trim => PROCESS_SET_QUOTA | PROCESS_QUERY_INFORMATION,
        Action::OpenLocation => PROCESS_QUERY_LIMITED_INFORMATION,
    };
    let h = match open(pid, rights) {
        Ok(h) => h,
        Err(o) => return o,
    };
    let image = image_of(&h);
    if guarded && (is_critical(pid, image.as_deref()) || critical_flag(&h) != Some(false)) {
        return Outcome::failed(REFUSED);
    }
    unsafe {
        match action {
            Action::End if TerminateProcess(h.0, 1) == 0 => os_failed("ending the process"),
            Action::Priority(c) if SetPriorityClass(h.0, c) == 0 => os_failed("setting the priority"),
            Action::Affinity(mask) => {
                let (mut cur, mut sys) = (0usize, 0usize);
                if GetProcessAffinityMask(h.0, &mut cur, &mut sys) == 0 {
                    return os_failed("reading the cores");
                }
                if mask & !(sys as u64) != 0 {
                    return Outcome::failed("that core mask names cores this PC does not have");
                }
                if SetProcessAffinityMask(h.0, mask as usize) == 0 { os_failed("setting the cores") } else { Outcome::done() }
            }
            Action::Trim if K32EmptyWorkingSet(h.0) == 0 => os_failed("trimming its memory"),
            Action::OpenLocation => open_location(image.as_deref()),
            _ => Outcome::done(),
        }
    }
}

/// `explorer.exe /select,"<image>"`: the path is the process's own image, never the caller's text
/// (threat model R14). Windows file names cannot hold `"`, so the quoting cannot be broken out of.
fn open_location(image: Option<&str>) -> Outcome {
    use std::os::windows::process::CommandExt;
    let Some(path) = image.filter(|p| !p.contains('"')) else { return Outcome::failed("cannot read where this program lives") };
    let windir = std::env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".into());
    match std::process::Command::new(format!(r"{windir}\explorer.exe")).raw_arg(format!("/select,\"{path}\"")).spawn() {
        Ok(_) => Outcome::done(),
        Err(e) => Outcome::failed(format!("cannot open Explorer: {e}")),
    }
}

#[cfg(test)]
#[path = "tests/action.rs"]
mod tests;
