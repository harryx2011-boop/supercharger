//! The Windows service manager: listing and reading run unelevated (the app's Services section);
//! changing a start type or starting and stopping a service needs the elevated CLI.

use std::ptr::null_mut;

use serde::{Deserialize, Serialize};
use windows_sys::Win32::Foundation::{GetLastError, ERROR_ACCESS_DENIED, ERROR_INSUFFICIENT_BUFFER, ERROR_MORE_DATA, ERROR_SERVICE_ALREADY_RUNNING, ERROR_SERVICE_NOT_ACTIVE};
use windows_sys::Win32::System::Services::{
    ChangeServiceConfig2W, ChangeServiceConfigW, CloseServiceHandle, ControlService, EnumServicesStatusExW, OpenSCManagerW, OpenServiceW, QueryServiceConfig2W,
    QueryServiceConfigW, QueryServiceStatus, StartServiceW, ENUM_SERVICE_STATUS_PROCESSW, QUERY_SERVICE_CONFIGW, SC_ENUM_PROCESS_INFO, SC_HANDLE,
    SC_MANAGER_CONNECT, SC_MANAGER_ENUMERATE_SERVICE, SERVICE_AUTO_START, SERVICE_CHANGE_CONFIG, SERVICE_CONFIG_DELAYED_AUTO_START_INFO, SERVICE_CONTROL_STOP,
    SERVICE_DELAYED_AUTO_START_INFO, SERVICE_DEMAND_START, SERVICE_DISABLED, SERVICE_NO_CHANGE, SERVICE_QUERY_CONFIG, SERVICE_QUERY_STATUS, SERVICE_RUNNING,
    SERVICE_START, SERVICE_STATE_ALL, SERVICE_STATUS, SERVICE_STOP, SERVICE_STOPPED, SERVICE_WIN32,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StartType {
    Auto,
    Delayed,
    Manual,
    Disabled,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RunState {
    Running,
    Stopped,
    Other,
}

impl StartType {
    pub fn parse(s: &str) -> Option<Self> {
        [Self::Auto, Self::Delayed, Self::Manual, Self::Disabled].into_iter().find(|t| t.name() == s)
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Auto => "auto",
            Self::Delayed => "delayed",
            Self::Manual => "manual",
            Self::Disabled => "disabled",
        }
    }
}

impl RunState {
    /// Only the two states a caller may ask for.
    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "running" => Some(Self::Running),
            "stopped" => Some(Self::Stopped),
            _ => None,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Running => "running",
            Self::Stopped => "stopped",
            Self::Other => "other",
        }
    }
}

/// The seam `service-set` and `service-undo` drive; tests use a fake, so they never touch a real service.
pub trait Scm {
    fn query(&self, name: &str) -> Result<(StartType, RunState), String>;
    fn set_start(&mut self, name: &str, start: StartType) -> Result<(), String>;
    fn set_state(&mut self, name: &str, state: RunState) -> Result<(), String>;
}

#[derive(Debug, Clone)]
pub struct Row {
    pub name: String,
    pub display: String,
    pub state: RunState,
    pub start: Option<StartType>,
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}

unsafe fn text(p: *const u16) -> String {
    if p.is_null() {
        return String::new();
    }
    let len = (0..).take_while(|&i| unsafe { *p.add(i) } != 0).count();
    String::from_utf16_lossy(unsafe { std::slice::from_raw_parts(p, len) })
}

fn os_error(what: &str) -> String {
    match unsafe { GetLastError() } {
        ERROR_ACCESS_DENIED => format!("{what}: needs administrator rights"),
        code => format!("{what}: {}", std::io::Error::from_raw_os_error(code as i32)),
    }
}

fn run_state(current: u32) -> RunState {
    match current {
        SERVICE_RUNNING => RunState::Running,
        SERVICE_STOPPED => RunState::Stopped,
        _ => RunState::Other,
    }
}

/// Closes on drop.
struct Handle(SC_HANDLE);

impl Drop for Handle {
    fn drop(&mut self) {
        unsafe { CloseServiceHandle(self.0) };
    }
}

fn manager(rights: u32) -> Result<Handle, String> {
    let h = unsafe { OpenSCManagerW(null_mut(), null_mut(), rights) };
    if h.is_null() { Err(os_error("service manager")) } else { Ok(Handle(h)) }
}

fn service(scm: &Handle, name: &str, rights: u32) -> Result<Handle, String> {
    let h = unsafe { OpenServiceW(scm.0, wide(name).as_ptr(), rights) };
    if h.is_null() { Err(os_error(&format!("service {name}"))) } else { Ok(Handle(h)) }
}

fn start_type(svc: &Handle) -> Option<StartType> {
    let mut needed = 0u32;
    unsafe { QueryServiceConfigW(svc.0, null_mut(), 0, &mut needed) };
    if unsafe { GetLastError() } != ERROR_INSUFFICIENT_BUFFER {
        return None;
    }
    let mut buf = vec![0u64; (needed as usize).div_ceil(8)];
    if unsafe { QueryServiceConfigW(svc.0, buf.as_mut_ptr().cast(), needed, &mut needed) } == 0 {
        return None;
    }
    let config = unsafe { &*(buf.as_ptr() as *const QUERY_SERVICE_CONFIGW) };
    let mut delayed = SERVICE_DELAYED_AUTO_START_INFO { fDelayedAutostart: 0 };
    let mut n = 0u32;
    let got = unsafe { QueryServiceConfig2W(svc.0, SERVICE_CONFIG_DELAYED_AUTO_START_INFO, (&mut delayed as *mut SERVICE_DELAYED_AUTO_START_INFO).cast(), size_of_val(&delayed) as u32, &mut n) };
    match config.dwStartType {
        SERVICE_AUTO_START if got != 0 && delayed.fDelayedAutostart != 0 => Some(StartType::Delayed),
        SERVICE_AUTO_START => Some(StartType::Auto),
        SERVICE_DEMAND_START => Some(StartType::Manual),
        SERVICE_DISABLED => Some(StartType::Disabled),
        _ => None,
    }
}

/// Every Win32 service with its state and start type, unelevated.
pub fn list() -> Result<Vec<Row>, String> {
    let scm = manager(SC_MANAGER_CONNECT | SC_MANAGER_ENUMERATE_SERVICE)?;
    let (mut buf, mut needed, mut count, mut resume) = (Vec::<u64>::new(), 0u32, 0u32, 0u32);
    let mut rows = vec![];
    loop {
        let ok = unsafe {
            EnumServicesStatusExW(scm.0, SC_ENUM_PROCESS_INFO, SERVICE_WIN32, SERVICE_STATE_ALL, buf.as_mut_ptr().cast(), (buf.len() * 8) as u32, &mut needed, &mut count, &mut resume, null_mut())
        } != 0;
        let more = !ok && unsafe { GetLastError() } == ERROR_MORE_DATA;
        if !ok && !more {
            return Err(os_error("listing services"));
        }
        let entries = unsafe { std::slice::from_raw_parts(buf.as_ptr() as *const ENUM_SERVICE_STATUS_PROCESSW, count as usize) };
        for e in entries {
            let name = unsafe { text(e.lpServiceName) };
            let start = service(&scm, &name, SERVICE_QUERY_CONFIG).ok().and_then(|s| start_type(&s));
            rows.push(Row { display: unsafe { text(e.lpDisplayName) }, state: run_state(e.ServiceStatusProcess.dwCurrentState), start, name });
        }
        if !more {
            return Ok(rows);
        }
        buf = vec![0u64; (needed as usize).div_ceil(8).max(buf.len())];
    }
}

pub struct Windows;

impl Scm for Windows {
    fn query(&self, name: &str) -> Result<(StartType, RunState), String> {
        let svc = service(&manager(SC_MANAGER_CONNECT)?, name, SERVICE_QUERY_CONFIG | SERVICE_QUERY_STATUS)?;
        let start = start_type(&svc).ok_or_else(|| format!("service {name} has no start type that can be changed"))?;
        let mut status: SERVICE_STATUS = unsafe { std::mem::zeroed() };
        if unsafe { QueryServiceStatus(svc.0, &mut status) } == 0 {
            return Err(os_error(&format!("service {name}")));
        }
        Ok((start, run_state(status.dwCurrentState)))
    }

    fn set_start(&mut self, name: &str, start: StartType) -> Result<(), String> {
        let svc = service(&manager(SC_MANAGER_CONNECT)?, name, SERVICE_CHANGE_CONFIG)?;
        let code = match start {
            StartType::Auto | StartType::Delayed => SERVICE_AUTO_START,
            StartType::Manual => SERVICE_DEMAND_START,
            StartType::Disabled => SERVICE_DISABLED,
        };
        let n = null_mut();
        if unsafe { ChangeServiceConfigW(svc.0, SERVICE_NO_CHANGE, code, SERVICE_NO_CHANGE, n, n, null_mut(), n, n, n, n) } == 0 {
            return Err(os_error(&format!("service {name}")));
        }
        if code == SERVICE_AUTO_START {
            let info = SERVICE_DELAYED_AUTO_START_INFO { fDelayedAutostart: (start == StartType::Delayed).into() };
            if unsafe { ChangeServiceConfig2W(svc.0, SERVICE_CONFIG_DELAYED_AUTO_START_INFO, (&info as *const SERVICE_DELAYED_AUTO_START_INFO).cast()) } == 0 {
                return Err(os_error(&format!("service {name} delayed start")));
            }
        }
        Ok(())
    }

    fn set_state(&mut self, name: &str, state: RunState) -> Result<(), String> {
        let scm = manager(SC_MANAGER_CONNECT)?;
        match state {
            RunState::Running => {
                let svc = service(&scm, name, SERVICE_START)?;
                let ok = unsafe { StartServiceW(svc.0, 0, null_mut()) } != 0;
                if ok || unsafe { GetLastError() } == ERROR_SERVICE_ALREADY_RUNNING { Ok(()) } else { Err(os_error(&format!("starting {name}"))) }
            }
            RunState::Stopped => {
                let svc = service(&scm, name, SERVICE_STOP)?;
                let mut status: SERVICE_STATUS = unsafe { std::mem::zeroed() };
                let ok = unsafe { ControlService(svc.0, SERVICE_CONTROL_STOP, &mut status) } != 0;
                if ok || unsafe { GetLastError() } == ERROR_SERVICE_NOT_ACTIVE { Ok(()) } else { Err(os_error(&format!("stopping {name}"))) }
            }
            RunState::Other => Err("a service can only be started or stopped".into()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_round_trip_and_only_running_or_stopped_can_be_asked_for() {
        for t in ["auto", "delayed", "manual", "disabled"] {
            assert_eq!(StartType::parse(t).map(StartType::name), Some(t));
        }
        assert_eq!(StartType::parse("boot"), None);
        assert_eq!(RunState::parse("other"), None);
        assert_eq!(serde_json::to_string(&StartType::Delayed).unwrap(), r#""delayed""#);
    }

    /// Read-only, on this PC: lists services and reads one, changing nothing.
    #[test]
    fn lists_and_reads_this_pcs_services() {
        let rows = list().expect("service list");
        assert!(rows.len() > 50, "{} services", rows.len());
        let rpc = rows.iter().find(|r| r.name.eq_ignore_ascii_case("RpcSs")).expect("RpcSs");
        assert_eq!((rpc.state, rpc.start), (RunState::Running, Some(StartType::Auto)));
        assert_eq!(Windows.query("RpcSs"), Ok((StartType::Auto, RunState::Running)));
        assert!(Windows.query("NoSuchService-supercharge").is_err());
    }
}
