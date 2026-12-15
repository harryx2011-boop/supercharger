//! The named pipe server (threat model R4, R5, R6, R8). One instance, served one client at a time,
//! with an explicit protected DACL, local clients only, and a 5 s limit on every read and write.

use std::io::{self, Read, Write};
use std::ptr::null_mut;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use supercharge_core::auth::authorize;
use supercharge_core::protocol::{decode_request, encode, read_frame, write_frame, Response};
use supercharge_core::PIPE_NAME;
use windows_sys::Win32::Foundation::{
    CloseHandle, GetLastError, LocalFree, ERROR_IO_PENDING, ERROR_PIPE_CONNECTED, HANDLE, INVALID_HANDLE_VALUE,
    WAIT_OBJECT_0,
};
use windows_sys::Win32::Security::Authorization::{ConvertStringSecurityDescriptorToSecurityDescriptorW, SDDL_REVISION_1};
use windows_sys::Win32::Security::{PSECURITY_DESCRIPTOR, SECURITY_ATTRIBUTES};
use windows_sys::Win32::Storage::FileSystem::{
    ReadFile, WriteFile, FILE_FLAG_FIRST_PIPE_INSTANCE, FILE_FLAG_OVERLAPPED, PIPE_ACCESS_DUPLEX,
};
use windows_sys::Win32::System::Pipes::{
    ConnectNamedPipe, CreateNamedPipeW, DisconnectNamedPipe, PIPE_READMODE_BYTE, PIPE_REJECT_REMOTE_CLIENTS,
    PIPE_TYPE_BYTE, PIPE_WAIT,
};
use windows_sys::Win32::System::Threading::{CreateEventW, ResetEvent, WaitForSingleObject};
use windows_sys::Win32::System::IO::{CancelIoEx, GetOverlappedResult, OVERLAPPED};

const IO_TIMEOUT_MS: u32 = 5_000;
const STOP_POLL_MS: u32 = 500;
const BUFFER: u32 = 4096;
const MAX_INSTANCES: u32 = 4;
/// FILE_READ_DATA | FILE_WRITE_DATA | FILE_READ_ATTRIBUTES | SYNCHRONIZE. No create-instance, WRITE_DAC or WRITE_OWNER.
const CLIENT_RIGHTS: u32 = 0x0010_0083;

/// R4: SYSTEM full, the one allowed user with read/write only, nobody else. `P` stops inherited ACEs.
/// The Medium label with no-read-up keeps Low-integrity processes from opening the pipe at all,
/// so they cannot hold the single instance.
pub fn sddl(allowed_sid: &str) -> Option<String> {
    let well_formed = allowed_sid.starts_with("S-1-")
        && allowed_sid[4..].split('-').all(|p| !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit()));
    well_formed.then(|| format!("D:P(A;;GA;;;SY)(A;;0x{CLIENT_RIGHTS:x};;;{allowed_sid})S:(ML;;NWNRNX;;;ME)"))
}

/// Milliseconds left before `deadline`, or None once it has passed.
fn remaining_ms(deadline: Instant, now: Instant) -> Option<u32> {
    let left = deadline.checked_duration_since(now)?.as_millis();
    (left > 0).then(|| left.min(u128::from(u32::MAX)) as u32)
}

/// Serves until `stop` is set. Fails closed if another process already owns the pipe name (R5).
pub fn serve(allowed_sid: &str, stop: &AtomicBool) -> Result<(), String> {
    let pipe = create(allowed_sid)?;
    let event = unsafe { CreateEventW(null_mut(), 1, 0, null_mut()) };
    if event.is_null() {
        return Err(format!("CreateEventW failed: {}", io::Error::last_os_error()));
    }
    let conn = Conn { pipe, event };
    while !stop.load(Ordering::SeqCst) {
        let connected = conn.accept(stop);
        if connected {
            conn.serve_one(allowed_sid);
        }
        // Every path disconnects: a failed connect (a client that came and went) otherwise leaves
        // the instance unusable and the loop spinning.
        unsafe { DisconnectNamedPipe(pipe) };
        if !connected {
            std::thread::sleep(Duration::from_millis(50));
        }
    }
    unsafe {
        CloseHandle(event);
        CloseHandle(pipe);
    }
    Ok(())
}

fn create(allowed_sid: &str) -> Result<HANDLE, String> {
    let sddl = sddl(allowed_sid).ok_or_else(|| format!("not a SID: {allowed_sid:?}"))?;
    let wide = |s: &str| s.encode_utf16().chain([0]).collect::<Vec<u16>>();
    let mut sd: PSECURITY_DESCRIPTOR = null_mut();
    if unsafe { ConvertStringSecurityDescriptorToSecurityDescriptorW(wide(&sddl).as_ptr(), SDDL_REVISION_1, &mut sd, null_mut()) } == 0 {
        return Err(format!("bad pipe DACL: {}", io::Error::last_os_error()));
    }
    let sa = SECURITY_ATTRIBUTES { nLength: size_of::<SECURITY_ATTRIBUTES>() as u32, lpSecurityDescriptor: sd, bInheritHandle: 0 };
    let pipe = unsafe {
        CreateNamedPipeW(
            wide(PIPE_NAME).as_ptr(),
            PIPE_ACCESS_DUPLEX | FILE_FLAG_FIRST_PIPE_INSTANCE | FILE_FLAG_OVERLAPPED,
            PIPE_TYPE_BYTE | PIPE_READMODE_BYTE | PIPE_WAIT | PIPE_REJECT_REMOTE_CLIENTS,
            MAX_INSTANCES,
            BUFFER,
            BUFFER,
            0,
            &sa,
        )
    };
    let err = io::Error::last_os_error();
    unsafe { LocalFree(sd) };
    if pipe == INVALID_HANDLE_VALUE {
        return Err(format!("{PIPE_NAME} is taken or cannot be created; not serving: {err}"));
    }
    Ok(pipe)
}

struct Conn {
    pipe: HANDLE,
    event: HANDLE,
}

impl Conn {
    /// Waits for a client in short slices so a stop request is seen.
    fn accept(&self, stop: &AtomicBool) -> bool {
        let mut ov: OVERLAPPED = unsafe { std::mem::zeroed() };
        ov.hEvent = self.event;
        unsafe { ResetEvent(self.event) };
        if unsafe { ConnectNamedPipe(self.pipe, &mut ov) } == 0 {
            match unsafe { GetLastError() } {
                ERROR_PIPE_CONNECTED => return true,
                ERROR_IO_PENDING => {}
                _ => return false,
            }
        }
        loop {
            if unsafe { WaitForSingleObject(self.event, STOP_POLL_MS) } == WAIT_OBJECT_0 {
                let mut n = 0;
                return unsafe { GetOverlappedResult(self.pipe, &ov, &mut n, 0) } != 0;
            }
            if stop.load(Ordering::SeqCst) {
                self.cancel(&ov);
                return false;
            }
        }
    }

    /// Each phase (request, reply, waiting for the client to close) gets one IO_TIMEOUT_MS deadline,
    /// so a client that trickles bytes cannot hold the instance (R8).
    fn serve_one(&self, allowed_sid: &str) {
        let mut io = Io::new(self);
        let Ok(body) = read_frame(&mut io) else { return };
        let Some(client) = crate::token::client(self.pipe) else {
            return eprintln!("refused: could not read the client token");
        };
        if let Err(why) = authorize(&client.sid, client.integrity, allowed_sid) {
            return eprintln!("refused {} (integrity 0x{:x}): {why:?}", client.sid, client.integrity);
        }
        let reply = match decode_request(&body) {
            Ok(request) => crate::verbs::handle(request, client.integrity >= crate::install::HIGH_RID),
            Err(code) => Response::err(code),
        };
        let mut io = Io::new(self);
        if write_frame(&mut io, &encode(&reply)).is_ok() {
            // Disconnecting drops unread data, so wait (bounded) for the client to read and close.
            let _ = Io::new(self).read(&mut [0u8; 1]);
        }
    }

    fn cancel(&self, ov: &OVERLAPPED) {
        let mut n = 0;
        unsafe {
            CancelIoEx(self.pipe, ov);
            GetOverlappedResult(self.pipe, ov, &mut n, 1);
        }
    }

    /// One overlapped read or write that gives up at `deadline`.
    fn transfer(&self, buf: *mut u8, len: usize, write: bool, deadline: Instant) -> io::Result<usize> {
        let Some(wait_ms) = remaining_ms(deadline, Instant::now()) else {
            return Err(io::ErrorKind::TimedOut.into());
        };
        let len = len.min(BUFFER as usize) as u32;
        let mut ov: OVERLAPPED = unsafe { std::mem::zeroed() };
        ov.hEvent = self.event;
        unsafe { ResetEvent(self.event) };
        let started = unsafe {
            if write {
                WriteFile(self.pipe, buf, len, null_mut(), &mut ov)
            } else {
                ReadFile(self.pipe, buf, len, null_mut(), &mut ov)
            }
        };
        if started == 0 && unsafe { GetLastError() } != ERROR_IO_PENDING {
            return Err(io::Error::last_os_error());
        }
        if unsafe { WaitForSingleObject(self.event, wait_ms) } != WAIT_OBJECT_0 {
            self.cancel(&ov);
            return Err(io::ErrorKind::TimedOut.into());
        }
        let mut n = 0;
        if unsafe { GetOverlappedResult(self.pipe, &ov, &mut n, 0) } == 0 {
            return Err(io::Error::last_os_error());
        }
        Ok(n as usize)
    }
}

/// The connection plus one deadline shared by every read or write in a phase.
struct Io<'a> {
    conn: &'a Conn,
    deadline: Instant,
}

impl<'a> Io<'a> {
    fn new(conn: &'a Conn) -> Self {
        Io { conn, deadline: Instant::now() + Duration::from_millis(u64::from(IO_TIMEOUT_MS)) }
    }
}

impl Read for Io<'_> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        self.conn.transfer(buf.as_mut_ptr(), buf.len(), false, self.deadline)
    }
}

impl Write for Io<'_> {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        self.conn.transfer(buf.as_ptr().cast_mut(), buf.len(), true, self.deadline)
    }
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::{remaining_ms, sddl};
    use std::time::{Duration, Instant};

    #[test]
    fn the_dacl_names_only_system_and_the_allowed_user_and_labels_the_pipe_medium() {
        assert_eq!(
            sddl("S-1-5-21-1-2-3-1001").as_deref(),
            Some("D:P(A;;GA;;;SY)(A;;0x100083;;;S-1-5-21-1-2-3-1001)S:(ML;;NWNRNX;;;ME)")
        );
    }

    #[test]
    fn a_frame_shares_one_deadline_across_every_read() {
        let start = Instant::now();
        let deadline = start + Duration::from_millis(5_000);
        assert_eq!(remaining_ms(deadline, start), Some(5_000));
        assert_eq!(remaining_ms(deadline, start + Duration::from_millis(4_900)), Some(100));
        assert_eq!(remaining_ms(deadline, start + Duration::from_millis(5_000)), None);
        assert_eq!(remaining_ms(deadline, start + Duration::from_secs(60)), None);
    }

    #[test]
    fn anything_but_a_numeric_sid_is_refused() {
        for bad in ["", "S-1-", "S-1-5-21-1)(A;;GA;;;WD", "WD", "S-1-5-x", "S-1-5--1"] {
            assert_eq!(sddl(bad), None, "{bad}");
        }
    }
}
