//! The only code here that runs `schtasks.exe`: the real System32 copy, argument arrays, no shell.
//! Its text comes back in the console (OEM) code page, or UTF-16 for some outputs.

use std::os::windows::process::CommandExt;
use std::path::PathBuf;
use std::process::{Command, Stdio};

use windows_sys::Win32::System::SystemInformation::GetSystemDirectoryW;
use windows_sys::Win32::System::Threading::CREATE_NO_WINDOW;

use super::apply::Sched;
use super::parse::{parse, Task};

#[link(name = "kernel32")]
extern "system" {
    fn MultiByteToWideChar(code_page: u32, flags: u32, src: *const u8, len: i32, dst: *mut u16, cap: i32) -> i32;
}

const CP_OEMCP: u32 = 1;

fn oem(b: &[u8]) -> String {
    if b.is_ascii() || b.len() > i32::MAX as usize {
        return String::from_utf8_lossy(b).into_owned();
    }
    let n = unsafe { MultiByteToWideChar(CP_OEMCP, 0, b.as_ptr(), b.len() as i32, std::ptr::null_mut(), 0) };
    let mut wide = vec![0u16; n.max(0) as usize];
    if n <= 0 || unsafe { MultiByteToWideChar(CP_OEMCP, 0, b.as_ptr(), b.len() as i32, wide.as_mut_ptr(), n) } != n {
        return String::from_utf8_lossy(b).into_owned();
    }
    String::from_utf16_lossy(&wide)
}

/// UTF-16 when it has a byte-order mark or NUL high bytes, else the OEM code page.
pub fn decode(b: &[u8]) -> String {
    if (b.len() >= 2 && b[1] == 0) || b.starts_with(&[0xff, 0xfe]) {
        let units: Vec<u16> = b.as_chunks::<2>().0.iter().map(|c| u16::from_le_bytes(*c)).collect();
        String::from_utf16_lossy(&units).trim_start_matches('\u{feff}').to_string()
    } else {
        oem(b)
    }
}

fn exe() -> Result<PathBuf, String> {
    let mut buf = [0u16; 260];
    let n = unsafe { GetSystemDirectoryW(buf.as_mut_ptr(), buf.len() as u32) } as usize;
    if n == 0 || n >= buf.len() {
        return Err("cannot find System32".into());
    }
    Ok(PathBuf::from(String::from_utf16_lossy(&buf[..n])).join("schtasks.exe"))
}

/// Runs one fixed verb and returns what it printed, or its error text.
pub fn schtasks(args: &[String]) -> Result<Vec<u8>, String> {
    let out = Command::new(exe()?).args(args).stdin(Stdio::null()).creation_flags(CREATE_NO_WINDOW).output().map_err(|e| format!("schtasks: {e}"))?;
    if out.status.success() {
        return Ok(out.stdout);
    }
    let why = decode(&out.stderr);
    let why = if why.trim().is_empty() { decode(&out.stdout) } else { why };
    Err(format!("schtasks: {}", why.trim()))
}

/// Every scheduled task now. A full listing takes a few seconds.
pub fn list() -> Result<Vec<Task>, String> {
    let csv = decode(&schtasks(&["/query".into(), "/fo".into(), "csv".into(), "/v".into()])?);
    Ok(parse(&csv))
}

/// The real Task Scheduler behind `apply`.
pub struct Windows;

impl Sched for Windows {
    fn list(&mut self) -> Result<Vec<Task>, String> {
        list()
    }

    fn export(&mut self, path: &str) -> Result<String, String> {
        schtasks(&["/query".into(), "/tn".into(), path.into(), "/xml".into()]).map(|b| decode(&b))
    }

    fn run(&mut self, args: &[String]) -> Result<(), String> {
        schtasks(args).map(|_| ())
    }
}

#[cfg(test)]
#[path = "tests/win.rs"]
mod tests;
