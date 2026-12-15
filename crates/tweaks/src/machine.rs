//! The facts about this PC that decide which tweaks apply to it. Pure rules read a `Machine`;
//! `Machine::detect` is the one place that gathers it from Windows.

use windows_sys::Win32::System::SystemInformation::GetPhysicallyInstalledSystemMemory;

use crate::adapter::{self, Adapter};
use crate::reg::{self, Data};

#[derive(Debug, Clone, Default)]
pub struct Machine {
    /// `CurrentBuildNumber`; 0 when unreadable.
    pub build: u32,
    /// Installed RAM in KB; 0 when unreadable.
    pub ram_kb: u64,
    pub adapters: Vec<Adapter>,
    /// Installed Windows services, lowercase.
    pub services: Vec<String>,
}

impl Machine {
    /// Reads the facts from Windows; anything unreadable stays at its empty value.
    pub fn detect() -> Self {
        Machine { build: build_number(), ram_kb: installed_ram_kb(), adapters: adapter::installed(), services: installed_services() }
    }
}

fn installed_services() -> Vec<String> {
    let names = reg::subkeys(r"HKLM\SYSTEM\CurrentControlSet\Services").unwrap_or_default();
    names.into_iter().map(|n| n.to_ascii_lowercase()).collect()
}

fn build_number() -> u32 {
    match reg::read(r"HKLM\SOFTWARE\Microsoft\Windows NT\CurrentVersion", "CurrentBuildNumber") {
        Ok(Data::Sz(s)) => s.trim().parse().unwrap_or(0),
        _ => 0,
    }
}

fn installed_ram_kb() -> u64 {
    let mut kb = 0u64;
    let ok = unsafe { GetPhysicallyInstalledSystemMemory(&mut kb) };
    if ok == 0 {
        0
    } else {
        kb
    }
}
