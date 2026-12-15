//! Drive space and network throughput for the live snapshot (spec F8), from sysinfo.

use serde::Serialize;
use std::time::Instant;
use sysinfo::{DiskRefreshKind, Disks, Networks};

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Disk {
    /// Mount point, e.g. `C:\`.
    pub mount: String,
    /// Volume label; empty when the drive has none.
    pub label: String,
    pub total_bytes: u64,
    pub free_bytes: u64,
}

pub struct Io {
    disks: Disks,
    nets: Networks,
    last: Instant,
}

impl Io {
    pub fn new() -> Self {
        Self { disks: Disks::new(), nets: Networks::new_with_refreshed_list(), last: Instant::now() }
    }

    /// Re-lists drives each call so a plugged-in USB drive shows up.
    pub fn disks(&mut self) -> Vec<Disk> {
        self.disks.refresh_specifics(true, DiskRefreshKind::nothing().with_storage());
        self.disks
            .list()
            .iter()
            .map(|d| Disk {
                mount: d.mount_point().display().to_string(),
                label: d.name().to_string_lossy().into_owned(),
                total_bytes: d.total_space(),
                free_bytes: d.available_space().min(d.total_space()),
            })
            .collect()
    }

    /// Bytes per second received and sent across all interfaces since the previous call.
    pub fn net_rates(&mut self) -> (f64, f64) {
        self.nets.refresh(true);
        let secs = self.last.elapsed().as_secs_f64();
        self.last = Instant::now();
        if secs <= 0.0 {
            return (0.0, 0.0);
        }
        let (rx, tx) = self.nets.list().values().fold((0u64, 0u64), |(r, t), n| (r + n.received(), t + n.transmitted()));
        (rx as f64 / secs, tx as f64 / secs)
    }
}
