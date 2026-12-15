//! Reads and writes each action kind on the real system. Reads work unelevated; writes need the
//! elevated CLI (HKCU writes excepted). Targets always come from the catalog action, never the caller.

use std::io::Read;
use std::os::windows::process::CommandExt;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::ptr::null_mut;
use std::time::{Duration, Instant};

use windows_sys::core::GUID;
use windows_sys::Win32::Foundation::{CloseHandle, LocalFree, ERROR_SUCCESS};
use windows_sys::Win32::Security::{GetTokenInformation, TokenElevation, TOKEN_ELEVATION, TOKEN_QUERY};
use windows_sys::Win32::System::Power::{
    PowerGetActiveScheme, PowerReadACValueIndex, PowerReadDCValueIndex, PowerSetActiveScheme, PowerWriteACValueIndex, PowerWriteDCValueIndex,
};
use windows_sys::Win32::System::Services::{
    ChangeServiceConfigW, CloseServiceHandle, OpenSCManagerW, OpenServiceW, SC_MANAGER_CONNECT, SERVICE_AUTO_START, SERVICE_CHANGE_CONFIG,
    SERVICE_DEMAND_START, SERVICE_DISABLED, SERVICE_NO_CHANGE,
};
use windows_sys::Win32::System::SystemInformation::GetSystemDirectoryW;
use windows_sys::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken, CREATE_NO_WINDOW};

use crate::catalog::{Action, StartType};
use crate::reg::{self, Data};
use crate::task_list::{self, Cache, Tasks};
use crate::val::{self, Val};

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}

fn os(what: &str, code: u32) -> String {
    format!("{what}: {}", std::io::Error::from_raw_os_error(code as i32))
}

pub fn read(a: &Action) -> Result<Val, String> {
    match a {
        Action::Reg { key, value, .. } => reg::read(key, value).map(Val::Reg),
        Action::Service { name, .. } => service_start(name)?.map(Val::Start).ok_or_else(|| format!("service {name} is not installed")),
        Action::Power { sub, setting, .. } => power_read(sub, setting),
        Action::Plan { .. } => active_scheme().map(|g| Val::Plan(val::guid_string(&g))),
        Action::Task { path, .. } => task_enabled(path).map(Val::Task),
    }
}

pub fn write(a: &Action, v: &Val) -> Result<(), String> {
    match (a, v) {
        (Action::Reg { key, value, .. }, Val::Reg(d)) => reg::write(key, value, d),
        (Action::Service { name, .. }, Val::Start(s)) => set_service(name, *s),
        (Action::Power { sub, setting, .. }, Val::Power { ac, dc, scheme }) => power_write(sub, setting, *ac, *dc, scheme),
        (Action::Plan { .. }, Val::Plan(g)) => set_scheme(g),
        (Action::Task { path, .. }, Val::Task(on)) => set_task(path, *on),
        _ => Err(format!("{}: value does not fit the action", a.key())),
    }
}

/// From the service's registry key, which Users may read; `None` when the service is not installed.
pub fn service_start(name: &str) -> Result<Option<StartType>, String> {
    match reg::read(&format!(r"HKLM\SYSTEM\CurrentControlSet\Services\{name}"), "Start")? {
        Data::Dword(2) => Ok(Some(StartType::Auto)),
        Data::Dword(3) => Ok(Some(StartType::Manual)),
        Data::Dword(4) => Ok(Some(StartType::Disabled)),
        Data::Absent => Ok(None),
        other => Err(format!("service {name} has start type {other:?}")),
    }
}

/// From `schtasks /Query /XML`, which an unelevated user may run (the registry tree under
/// `TaskCache` is closed to them, proven on Harry's PC 2026-12-02). `Ok(false)` only when the list
/// came back and the task is not in it; a tool that failed is an `Err`.
pub fn task_exists(path: &str) -> Result<bool, String> {
    Ok(task_state(path)?.is_some())
}

/// The answer is held for this long so one refresh runs one process, not one per tweak.
const TASK_TTL: Duration = Duration::from_secs(5);
static TASKS: Cache = Cache::new();

/// Drops the held list: the next task read asks Windows again. Called at the start of a refresh
/// and after a task is changed.
pub fn forget_tasks() {
    TASKS.clear();
}

fn all_tasks() -> Result<std::sync::Arc<Tasks>, String> {
    TASKS.get(TASK_TTL, || task_list::parse(&schtasks(&["/Query", "/XML"])?))
}

fn task_state(path: &str) -> Result<Option<bool>, String> {
    task_list::state(&*all_tasks()?, path)
}

fn set_service(name: &str, start: StartType) -> Result<(), String> {
    let code = match start {
        StartType::Auto => SERVICE_AUTO_START,
        StartType::Manual => SERVICE_DEMAND_START,
        StartType::Disabled => SERVICE_DISABLED,
    };
    unsafe {
        let scm = OpenSCManagerW(null_mut(), null_mut(), SC_MANAGER_CONNECT);
        if scm.is_null() {
            return Err(format!("service manager: {}", std::io::Error::last_os_error()));
        }
        let svc = OpenServiceW(scm, wide(name).as_ptr(), SERVICE_CHANGE_CONFIG);
        let result = if svc.is_null() {
            Err(format!("service {name}: {}", std::io::Error::last_os_error()))
        } else {
            let ok = ChangeServiceConfigW(svc, SERVICE_NO_CHANGE, code, SERVICE_NO_CHANGE, null_mut(), null_mut(), null_mut(), null_mut(), null_mut(), null_mut(), null_mut());
            let r = if ok != 0 { Ok(()) } else { Err(format!("service {name}: {}", std::io::Error::last_os_error())) };
            CloseServiceHandle(svc);
            r
        };
        CloseServiceHandle(scm);
        result
    }
}

fn active_scheme() -> Result<GUID, String> {
    unsafe {
        let mut p: *mut GUID = null_mut();
        let rc = PowerGetActiveScheme(null_mut(), &mut p);
        if rc != ERROR_SUCCESS || p.is_null() {
            return Err(os("active power plan", rc));
        }
        let g = *p;
        LocalFree(p.cast());
        Ok(g)
    }
}

fn guids(sub: &str, setting: &str) -> Result<(GUID, GUID), String> {
    Ok((val::guid(sub).ok_or("bad GUID")?, val::guid(setting).ok_or("bad GUID")?))
}

fn power_read(sub: &str, setting: &str) -> Result<Val, String> {
    let (s, (g, k)) = (active_scheme()?, guids(sub, setting)?);
    let (mut ac, mut dc) = (0u32, 0u32);
    let rc = unsafe { PowerReadACValueIndex(null_mut(), &s, &g, &k, &mut ac) };
    let rc2 = unsafe { PowerReadDCValueIndex(null_mut(), &s, &g, &k, &mut dc) };
    match (rc, rc2) {
        (ERROR_SUCCESS, ERROR_SUCCESS) => Ok(Val::Power { ac, dc, scheme: val::Scheme(Some(val::guid_string(&s))) }),
        (ERROR_SUCCESS, e) | (e, _) => Err(os(&format!("power setting {setting}"), e)),
    }
}

/// Writes the value into `scheme` (the active plan when `None`). Re-activates the plan so the
/// change takes effect now, but only when it is the active one: a write never switches plans.
fn power_write(sub: &str, setting: &str, ac: u32, dc: u32, scheme: &val::Scheme) -> Result<(), String> {
    let (active, (g, k)) = (active_scheme()?, guids(sub, setting)?);
    let s = match &scheme.0 {
        Some(id) => val::guid(id).ok_or("bad plan GUID")?,
        None => active,
    };
    unsafe {
        let rc = PowerWriteACValueIndex(null_mut(), &s, &g, &k, ac);
        let rc2 = PowerWriteDCValueIndex(null_mut(), &s, &g, &k, dc);
        for e in [rc, rc2] {
            if e != ERROR_SUCCESS {
                return Err(os(&format!("power setting {setting}"), e));
            }
        }
        if val::guid_string(&s) != val::guid_string(&active) {
            return Ok(());
        }
        match PowerSetActiveScheme(null_mut(), &s) {
            ERROR_SUCCESS => Ok(()),
            e => Err(os("power plan", e)),
        }
    }
}

fn set_scheme(g: &str) -> Result<(), String> {
    let guid = val::guid(g).ok_or("bad plan GUID")?;
    match unsafe { PowerSetActiveScheme(null_mut(), &guid) } {
        ERROR_SUCCESS => Ok(()),
        e => Err(os(&format!("power plan {g}"), e)),
    }
}

/// `schtasks.exe` from the real System32 (not PATH or an environment variable). Only fixed
/// argument lists run: the task list takes no task name, and a change gets a path the catalog
/// validated (`\Microsoft\Windows\...`). Killed after `SCHTASKS_LIMIT`.
fn schtasks(args: &[&str]) -> Result<String, String> {
    let mut buf = [0u16; 260];
    let n = unsafe { GetSystemDirectoryW(buf.as_mut_ptr(), buf.len() as u32) } as usize;
    if n == 0 || n >= buf.len() {
        return Err("cannot find System32".into());
    }
    let exe = PathBuf::from(String::from_utf16_lossy(&buf[..n])).join("schtasks.exe");
    let mut child = Command::new(exe)
        .args(args)
        .creation_flags(CREATE_NO_WINDOW)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("schtasks: {e}"))?;
    // Both pipes drain on their own threads: the task list is far larger than a pipe buffer.
    let drain = |mut r: Box<dyn Read + Send>| {
        std::thread::spawn(move || {
            let mut b = vec![];
            let _ = r.read_to_end(&mut b);
            b
        })
    };
    let (out, err) = match (child.stdout.take(), child.stderr.take()) {
        (Some(o), Some(e)) => (drain(Box::new(o)), drain(Box::new(e))),
        _ => return Err("schtasks: no output pipe".into()),
    };
    let deadline = Instant::now() + SCHTASKS_LIMIT;
    let status = loop {
        match child.try_wait() {
            Ok(Some(st)) => break st,
            Ok(None) if Instant::now() < deadline => std::thread::sleep(Duration::from_millis(10)),
            Ok(None) => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(format!("schtasks {}: no answer in {} s", args.join(" "), SCHTASKS_LIMIT.as_secs()));
            }
            Err(e) => return Err(format!("schtasks: {e}")),
        }
    };
    let (stdout, stderr) = (out.join().unwrap_or_default(), err.join().unwrap_or_default());
    if !status.success() {
        return Err(format!("schtasks {}: {}", args.join(" "), decode(&stderr).trim()));
    }
    Ok(decode(&stdout))
}

const SCHTASKS_LIMIT: Duration = Duration::from_secs(30);

fn decode(b: &[u8]) -> String {
    if (b.len() >= 2 && b[1] == 0) || b.starts_with(&[0xff, 0xfe]) {
        let units: Vec<u16> = b.as_chunks::<2>().0.iter().map(|c| u16::from_le_bytes(*c)).collect();
        String::from_utf16_lossy(&units).trim_start_matches('\u{feff}').to_string()
    } else {
        String::from_utf8_lossy(b).into_owned()
    }
}

/// The task-level `<Settings><Enabled>` (absent means enabled); trigger-level flags are ignored.
pub fn enabled_in_xml(xml: &str) -> Option<bool> {
    let start = xml.find("<Settings>")?;
    let end = xml[start..].find("</Settings>")? + start;
    Some(!xml[start..end].contains("<Enabled>false</Enabled>"))
}

fn task_enabled(path: &str) -> Result<bool, String> {
    task_state(path)?.ok_or_else(|| format!("task {path} is not registered"))
}

fn set_task(path: &str, on: bool) -> Result<(), String> {
    let done = schtasks(&["/Change", "/TN", path, if on { "/ENABLE" } else { "/DISABLE" }]).map(|_| ());
    forget_tasks();
    done
}

/// True when this process runs with an elevated (High-integrity admin) token.
pub fn is_elevated() -> bool {
    unsafe {
        let mut tok = null_mut();
        if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut tok) == 0 {
            return false;
        }
        let mut e = TOKEN_ELEVATION { TokenIsElevated: 0 };
        let mut len = 0u32;
        let ok = GetTokenInformation(tok, TokenElevation, (&mut e as *mut TOKEN_ELEVATION).cast(), size_of::<TOKEN_ELEVATION>() as u32, &mut len);
        CloseHandle(tok);
        ok != 0 && e.TokenIsElevated != 0
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn schtasks_output_decodes_utf16_and_utf8() {
        assert_eq!(super::decode(&[0xff, 0xfe, b'<', 0, b'a', 0]), "<a");
        assert_eq!(super::decode(b"<a>"), "<a>");
    }
}
