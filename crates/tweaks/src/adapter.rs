//! Display adapters: who made each one, and the Display class key each one's settings live under.

use serde::Deserialize;

use crate::reg;

/// The Display class; each installed adapter has a numbered subkey of it.
pub const DISPLAY_CLASS: &str = r"HKLM\SYSTEM\CurrentControlSet\Control\Class\{4d36e968-e325-11ce-bfc1-08002be10318}";

/// What a catalog registry key says to mean "the Display class key of the tweak's GPU vendor".
pub const PLACEHOLDER: &str = "{display-adapter}";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Vendor {
    Nvidia,
    Amd,
    Intel,
}

/// One subkey of the Display class (`0000`, `0001`, ...) and the vendor its `MatchingDeviceId` names.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Adapter {
    pub index: String,
    pub vendor: Option<Vendor>,
}

/// The vendor in a PCI hardware id such as `pci\ven_10de&dev_2684`.
pub fn vendor_of(matching_device_id: &str) -> Option<Vendor> {
    let id = matching_device_id.to_ascii_lowercase();
    let at = id.find("ven_")? + 4;
    match id.get(at..at + 4)? {
        "10de" => Some(Vendor::Nvidia),
        "1002" => Some(Vendor::Amd),
        "8086" => Some(Vendor::Intel),
        _ => None,
    }
}

/// The Display class keys of the adapters made by `vendor`.
pub fn class_keys(vendor: Vendor, adapters: &[Adapter]) -> Vec<String> {
    adapters.iter().filter(|a| a.vendor == Some(vendor)).map(|a| format!(r"{DISPLAY_CLASS}\{}", a.index)).collect()
}

/// Reads the adapters from the Display class key; unreadable ones are left out.
pub fn installed() -> Vec<Adapter> {
    let Ok(names) = reg::subkeys(DISPLAY_CLASS) else { return vec![] };
    names
        .into_iter()
        .filter(|n| n.len() == 4 && n.chars().all(|c| c.is_ascii_digit()))
        .map(|index| {
            let id = reg::read(&format!(r"{DISPLAY_CLASS}\{index}"), "MatchingDeviceId");
            Adapter { vendor: id.ok().and_then(|d| if let reg::Data::Sz(s) = d { vendor_of(&s) } else { None }), index }
        })
        .collect()
}
