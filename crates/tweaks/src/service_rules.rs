//! The start-type order the catalog respects when it applies: Auto > Manual > Disabled, and a
//! tweak only ever lowers a service, never raises it.

use crate::catalog::{Action, StartType, Tweak};

fn rank(s: StartType) -> u8 {
    match s {
        StartType::Auto => 2,
        StartType::Manual => 1,
        StartType::Disabled => 0,
    }
}

/// Setting `target` on a service now at `current` would start it more eagerly than it is.
pub fn raises(current: StartType, target: StartType) -> bool {
    rank(target) > rank(current)
}

/// A service at `current` already counts as set to `target`: it is no more eager than the target.
pub fn holds(current: StartType, target: StartType) -> bool {
    rank(current) <= rank(target)
}

/// The one tweak that sets many services at once.
pub const LEAN_ID: &str = "services-lean";

/// Services `LEAN_ID` never names: sign-in, audio, networking, security, updates, input and
/// restore-point plumbing, plus the guest tools of virtual machines.
pub const LEAN_DENY: &[&str] = &[
    "Appinfo", "AppXSvc", "Audiosrv", "AudioEndpointBuilder", "BDESVC", "BFE", "BITS", "BrokerInfrastructure", "CDPSvc", "ClipSVC",
    "CoreMessagingRegistrar", "CryptSvc", "DcomLaunch", "Dhcp", "DispBrokerDesktopSvc", "Dnscache", "EFS", "EventLog", "EventSystem",
    "FontCache", "gpsvc", "hidserv", "KeyIso", "LanmanServer", "LanmanWorkstation", "LSM", "mpssvc", "msiserver", "netprofm", "NlaSvc",
    "nsi", "PlugPlay", "Power", "ProfSvc", "RpcEptMapper", "RpcSs", "SamSs", "Schedule", "SecurityHealthService", "SENS", "SessionEnv",
    "ShellHWDetection", "Spooler", "sppsvc", "StateRepository", "swprv", "SystemEventsBroker", "TabletInputService",
    "TermService", "TextInputManagementService", "Themes", "TimeBrokerSvc", "TrustedInstaller", "UmRdpService", "UserManager",
    "UsoSvc", "VaultSvc", "VGAuthService", "VMTools", "vm3dservice", "VSS", "W32Time", "WaaSMedicSvc", "Wcmsvc", "WdNisSvc",
    "webthreatdefsvc", "WinDefend", "Winmgmt", "WlanSvc", "WpnService", "wscsvc", "wuauserv",
];

/// Service names compare without case.
pub fn is_denied(name: &str) -> bool {
    LEAN_DENY.iter().any(|d| d.eq_ignore_ascii_case(name))
}

/// `LEAN_ID` may only set `manual`, and never on a denied service.
pub fn check_lean(t: &Tweak) -> Result<(), String> {
    for a in &t.actions {
        match a {
            Action::Service { name, on: StartType::Manual, .. } if !is_denied(name) => {}
            Action::Service { name, .. } => return Err(format!("{name} must not be in {LEAN_ID}: only manual, and not a denied service")),
            _ => return Err(format!("{LEAN_ID} holds service actions only")),
        }
    }
    Ok(())
}
