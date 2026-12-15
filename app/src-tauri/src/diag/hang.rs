//! The hang watcher (goal 2): the service runs in session 0 and cannot see the desktop, so the
//! app checks the window in front about every 500 ms and marks a hang with `StutterMark` once it
//! has not answered for 2 s. `IsHungAppWindow` alone only trips after 5 s, so a `WM_NULL` with a
//! 2 s timeout catches the shorter hangs.

use std::time::Duration;

use supercharge_cli::{call, Server};
use supercharge_core::diag::StutterKind;
use supercharge_core::profiles::RecorderSensitivity;
use supercharge_core::protocol::{Request, Response};
use windows_sys::Win32::Foundation::{GetLastError, ERROR_TIMEOUT, HWND};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    GetForegroundWindow, GetWindowThreadProcessId, IsHungAppWindow, SendMessageTimeoutW, SMTO_ABORTIFHUNG, WM_NULL,
};

pub const HANG_MS: u64 = 2_000;
/// A Sensitive profile (Gaming) marks a hang at half that: a 1 s freeze is a visible hitch in a
/// game, and 1 s is still twice the 500 ms poll, so a busy window's brief stall is not mistaken for one.
pub const HANG_SENSITIVE_MS: u64 = 1_000;
/// How often the watcher re-reads which profile is on (every Nth poll).
const PROFILE_EVERY: u32 = 20;

/// How long a window must not answer before the hang is marked.
pub fn hang_limit_ms(recorder: RecorderSensitivity) -> u64 {
    match recorder {
        RecorderSensitivity::Normal => HANG_MS,
        RecorderSensitivity::Sensitive => HANG_SENSITIVE_MS,
    }
}
const EVERY: Duration = Duration::from_millis(500);

/// Remembers the window it marked, so one hang marks once.
#[derive(Default)]
pub struct HangWatch {
    marked: Option<isize>,
}

impl HangWatch {
    /// `unresponsive_ms`: how long the window has not answered, None when it answers. True: mark now.
    pub fn observe(&mut self, hwnd: isize, unresponsive_ms: Option<u64>, limit_ms: u64) -> bool {
        match unresponsive_ms {
            Some(ms) if ms >= limit_ms && self.marked != Some(hwnd) => {
                self.marked = Some(hwnd);
                true
            }
            None if self.marked == Some(hwnd) => {
                self.marked = None;
                false
            }
            _ => false,
        }
    }
}

/// How long `hwnd` has not answered, at least: 5 s when Windows already calls it hung, `limit_ms`
/// when a `WM_NULL` timed out. None when it answered or cannot be asked (a window running as admin).
fn unresponsive_ms(hwnd: HWND, limit_ms: u64) -> Option<u64> {
    if unsafe { IsHungAppWindow(hwnd) } != 0 {
        return Some(5_000);
    }
    let mut result = 0usize;
    let sent = unsafe { SendMessageTimeoutW(hwnd, WM_NULL, 0, 0, SMTO_ABORTIFHUNG, limit_ms as u32, &mut result) };
    (sent == 0 && unsafe { GetLastError() } == ERROR_TIMEOUT).then_some(limit_ms)
}

pub fn spawn() {
    std::thread::spawn(|| {
        let me = std::process::id();
        let mut watch = HangWatch::default();
        let (mut recorder, mut polls) = (RecorderSensitivity::Normal, 0u32);
        loop {
            std::thread::sleep(EVERY);
            if polls % PROFILE_EVERY == 0 {
                // The service may be down or too old to answer: the last setting stays.
                if let Ok(Response::Profiles { state }) = call(Server::Service, &Request::ProfilesGet) {
                    recorder = state.recorder();
                }
            }
            polls = polls.wrapping_add(1);
            let hwnd = unsafe { GetForegroundWindow() };
            if hwnd.is_null() {
                continue;
            }
            let mut pid = 0;
            unsafe { GetWindowThreadProcessId(hwnd, &mut pid) };
            if pid == 0 || pid == me {
                continue;
            }
            let limit = hang_limit_ms(recorder);
            if watch.observe(hwnd as isize, unresponsive_ms(hwnd, limit), limit) {
                // Without the service there is no recorder to save; the next hang tries again.
                let _ = call(Server::Service, &Request::StutterMark { kind: StutterKind::Hang, pid: Some(pid) });
            }
        }
    });
}

#[cfg(test)]
#[path = "tests/hang.rs"]
mod tests;
