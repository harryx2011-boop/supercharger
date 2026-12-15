//! Read-only NVML for GPU 0 (System32 only, threat model R16): the power limits the dial needs and
//! the offsets and fan policy the GPU tab's applied banner shows. No setter appears here; GPU writes
//! go through the service (R12).

use libloading::os::windows::{Library, LOAD_LIBRARY_SEARCH_SYSTEM32};
use std::ffi::{c_uint, c_void};

type Dev = *mut c_void;

/// NVML_CLOCK_GRAPHICS and NVML_CLOCK_MEM.
pub const CLOCK_GRAPHICS: u32 = 0;
pub const CLOCK_MEM: u32 = 2;

/// nvmlClockOffset_v1: version, type, pstate (0 = P0), offset, min, max.
#[repr(C)]
#[derive(Default)]
struct ClockOffset {
    version: c_uint,
    clock_type: c_uint,
    pstate: c_uint,
    offset_mhz: i32,
    min_mhz: i32,
    max_mhz: i32,
}

pub struct Nvml {
    lib: Library,
    dev: Dev,
}

// The device handle is an opaque NVML pointer, valid for the process and usable from any thread.
unsafe impl Send for Nvml {}

/// Power limits in watts: in force now, stock, and the card's ceiling.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Limits {
    pub now_w: u32,
    pub stock_w: u32,
    pub max_w: u32,
}

impl Nvml {
    /// None when there is no NVIDIA driver or no GPU 0.
    pub fn open() -> Option<Self> {
        unsafe {
            let lib = Library::load_with_flags("nvml.dll", LOAD_LIBRARY_SEARCH_SYSTEM32).ok()?;
            let init = *lib.get::<unsafe extern "C" fn() -> c_uint>(b"nvmlInit_v2\0").ok()?;
            if init() != 0 {
                return None;
            }
            let by_index = *lib.get::<unsafe extern "C" fn(c_uint, *mut Dev) -> c_uint>(b"nvmlDeviceGetHandleByIndex_v2\0").ok()?;
            let mut dev: Dev = std::ptr::null_mut();
            (by_index(0, &mut dev) == 0).then_some(Self { lib, dev })
        }
    }

    fn uint(&self, name: &[u8]) -> Option<u32> {
        unsafe {
            let f = self.lib.get::<unsafe extern "C" fn(Dev, *mut c_uint) -> c_uint>(name).ok()?;
            let mut v = 0;
            (f(self.dev, &mut v) == 0).then_some(v)
        }
    }

    pub fn limits(&self) -> Option<Limits> {
        let (mut lo, mut hi) = (0, 0);
        unsafe {
            let f = self.lib.get::<unsafe extern "C" fn(Dev, *mut c_uint, *mut c_uint) -> c_uint>(b"nvmlDeviceGetPowerManagementLimitConstraints\0").ok()?;
            if f(self.dev, &mut lo, &mut hi) != 0 {
                return None;
            }
        }
        Some(Limits {
            now_w: self.uint(b"nvmlDeviceGetPowerManagementLimit\0")? / 1000,
            stock_w: self.uint(b"nvmlDeviceGetPowerManagementDefaultLimit\0")? / 1000,
            max_w: hi / 1000,
        })
    }

    /// The P0 offset of `clock_type` in MHz.
    pub fn offset_mhz(&self, clock_type: u32) -> Option<i32> {
        unsafe {
            let f = self.lib.get::<unsafe extern "C" fn(Dev, *mut ClockOffset) -> c_uint>(b"nvmlDeviceGetClockOffsets\0").ok()?;
            let mut o = ClockOffset { version: size_of::<ClockOffset>() as c_uint | (1 << 24), clock_type, ..Default::default() };
            (f(self.dev, &mut o) == 0).then_some(o.offset_mhz)
        }
    }

    /// True when every fan follows the driver's automatic curve (policy 0); None when unknown.
    pub fn fan_auto(&self) -> Option<bool> {
        let fans = self.uint(b"nvmlDeviceGetNumFans\0")?;
        unsafe {
            let f = self.lib.get::<unsafe extern "C" fn(Dev, c_uint, *mut c_uint) -> c_uint>(b"nvmlDeviceGetFanControlPolicy_v2\0").ok()?;
            let mut auto = true;
            for fan in 0..fans {
                let mut policy = 0;
                if f(self.dev, fan, &mut policy) != 0 {
                    return None;
                }
                auto &= policy == 0;
            }
            Some(auto)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_this_pcs_limits_and_offsets_when_there_is_a_card() {
        assert_eq!(size_of::<ClockOffset>(), 24);
        match Nvml::open() {
            Some(n) => {
                let l = n.limits().expect("power limits");
                assert!(l.stock_w > 0 && l.max_w >= l.stock_w, "{l:?}");
                println!("{l:?} core {:?} mem {:?} fan auto {:?}", n.offset_mhz(CLOCK_GRAPHICS), n.offset_mhz(CLOCK_MEM), n.fan_auto());
            }
            None => println!("no NVIDIA GPU on this PC"),
        }
    }
}
