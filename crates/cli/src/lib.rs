//! Pipe client, shared later by the app and the MCP server (threat model R7): opens the pipe at
//! Identification level, so the server cannot act as us, and checks the server is the Supercharge
//! service before sending anything.

pub mod agent;
pub mod args;
pub mod diag;
pub mod tools;
pub mod trust;

use std::fs::{File, OpenOptions};
use std::os::windows::fs::OpenOptionsExt;
use std::os::windows::io::AsRawHandle;
use std::ptr::null_mut;

use supercharge_core::protocol::{decode_response, encode, read_frame, write_frame, Request, Response};
use supercharge_core::PIPE_NAME;
use windows_sys::Win32::Storage::FileSystem::{SECURITY_IDENTIFICATION, SECURITY_SQOS_PRESENT};
use windows_sys::Win32::System::Pipes::{GetNamedPipeServerProcessId, WaitNamedPipeW};
use windows_sys::Win32::System::Services::{
    CloseServiceHandle, OpenSCManagerW, OpenServiceW, QueryServiceStatusEx, SC_MANAGER_CONNECT, SC_STATUS_PROCESS_INFO,
    SERVICE_QUERY_STATUS, SERVICE_STATUS_PROCESS,
};

const SERVICE_NAME: &str = "supercharge";
const ERROR_PIPE_BUSY: i32 = 231;
/// FILE_READ_DATA | FILE_WRITE_DATA | FILE_READ_ATTRIBUTES | SYNCHRONIZE, as in the service's pipe DACL.
const CLIENT_RIGHTS: u32 = 0x0010_0083;

/// Which process must own the pipe. `Pid` is for testing against `supercharge-service console`.
pub enum Server {
    Service,
    Pid(u32),
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}

/// The running service's PID, or None when it is not installed or not running.
pub fn service_pid() -> Option<u32> {
    unsafe {
        let scm = OpenSCManagerW(null_mut(), null_mut(), SC_MANAGER_CONNECT);
        if scm.is_null() {
            return None;
        }
        let svc = OpenServiceW(scm, wide(SERVICE_NAME).as_ptr(), SERVICE_QUERY_STATUS);
        let mut status: SERVICE_STATUS_PROCESS = std::mem::zeroed();
        let mut needed = 0;
        let ok = !svc.is_null()
            && QueryServiceStatusEx(svc, SC_STATUS_PROCESS_INFO, (&mut status as *mut SERVICE_STATUS_PROCESS).cast(), size_of::<SERVICE_STATUS_PROCESS>() as u32, &mut needed) != 0;
        if !svc.is_null() {
            CloseServiceHandle(svc);
        }
        CloseServiceHandle(scm);
        (ok && status.dwProcessId != 0).then_some(status.dwProcessId)
    }
}

fn open() -> Result<File, String> {
    // Ask for exactly the rights the pipe DACL grants (R4); GENERIC_READ | GENERIC_WRITE asks for more and is denied.
    let try_open = || {
        OpenOptions::new()
            .access_mode(CLIENT_RIGHTS)
            .security_qos_flags(SECURITY_SQOS_PRESENT | SECURITY_IDENTIFICATION)
            .open(PIPE_NAME)
    };
    retry_busy(BUSY_TRIES, try_open, || unsafe {
        WaitNamedPipeW(wide(PIPE_NAME).as_ptr(), 2_000);
    })
    .map_err(|e| format!("cannot open {PIPE_NAME}: {e}"))
}

/// The service serves one client at a time and the app asks from several threads, so a freed
/// instance can go to another caller: wait and try again a few times before giving up.
const BUSY_TRIES: u32 = 5;

fn retry_busy<T>(tries: u32, mut open: impl FnMut() -> std::io::Result<T>, mut wait: impl FnMut()) -> std::io::Result<T> {
    let mut last = open();
    for _ in 1..tries {
        match &last {
            Err(e) if e.raw_os_error() == Some(ERROR_PIPE_BUSY) => {
                wait();
                last = open();
            }
            _ => break,
        }
    }
    last
}

/// R7: refuse to talk to a pipe owned by any other process.
fn check_owner(pipe: &File, server: &Server) -> Result<(), String> {
    let mut owner = 0;
    if unsafe { GetNamedPipeServerProcessId(pipe.as_raw_handle(), &mut owner) } == 0 {
        return Err("cannot read the pipe owner".into());
    }
    let want = match server {
        Server::Service => service_pid().ok_or("the Supercharger service is not running")?,
        Server::Pid(pid) => *pid,
    };
    if owner != want {
        return Err(format!("pipe not owned by the Supercharger service (owner pid {owner}, expected {want})"));
    }
    Ok(())
}

pub fn call(server: Server, request: &Request) -> Result<Response, String> {
    let mut pipe = open()?;
    check_owner(&pipe, &server)?;
    write_frame(&mut pipe, &encode(request)).map_err(|e| format!("send: {e}"))?;
    let body = read_frame(&mut pipe).map_err(|e| format!("no reply (refused or closed): {e:?}"))?;
    decode_response(&body).ok_or_else(|| "unreadable reply".into())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io;

    fn busy() -> io::Error {
        io::Error::from_raw_os_error(ERROR_PIPE_BUSY)
    }

    #[test]
    fn a_busy_pipe_is_waited_out_across_several_tries() {
        let mut left = 3;
        let mut waits = 0;
        let got = retry_busy(BUSY_TRIES, || if left > 0 { left -= 1; Err(busy()) } else { Ok(7) }, || waits += 1);
        assert_eq!((got.ok(), waits), (Some(7), 3), "three busy answers, then the pipe opens");
    }

    #[test]
    fn a_pipe_busy_on_every_try_gives_up_and_other_errors_do_not_wait() {
        let mut waits = 0;
        let got: io::Result<()> = retry_busy(BUSY_TRIES, || Err(busy()), || waits += 1);
        assert_eq!((got.unwrap_err().raw_os_error(), waits), (Some(ERROR_PIPE_BUSY), BUSY_TRIES - 1));
        let mut waits = 0;
        let got: io::Result<()> = retry_busy(BUSY_TRIES, || Err(io::Error::from_raw_os_error(2)), || waits += 1);
        assert_eq!((got.unwrap_err().raw_os_error(), waits), (Some(2), 0), "not found is not busy");
    }
}
