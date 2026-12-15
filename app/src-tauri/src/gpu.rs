//! Read-only NVML reader for the live snapshot (spec S10). Loaded from System32 only,
//! like `spikes/nvml` (review R16). Writes stay in the elevated service.

use libloading::os::windows::{Library, LOAD_LIBRARY_SEARCH_SYSTEM32};
use serde::Serialize;
use std::ffi::{c_char, c_uint, c_void, CStr};

type Dev = *mut c_void;

#[repr(C)]
#[derive(Default)]
struct Util {
    gpu: c_uint,
    memory: c_uint,
}

#[repr(C)]
#[derive(Default)]
struct Mem {
    total: u64,
    free: u64,
    used: u64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Gpu {
    pub name: String,
    pub util: u32,
    pub temp_c: u32,
    pub watts: f64,
    pub vram_used: u64,
    pub vram_total: u64,
    /// Power limit range and stock value in watts; 0 when the driver does not report them.
    pub limit_min_w: u32,
    pub limit_max_w: u32,
    pub limit_default_w: u32,
    pub fans: u32,
    /// The power limit in force now, in watts; null when unknown.
    pub limit_w: Option<u32>,
    /// Fan 0 control policy: true = the driver's automatic curve; null when unknown.
    pub fan_auto: Option<bool>,
    /// Current graphics and memory clocks and fan 0 speed; null when unknown.
    pub core_mhz: Option<u32>,
    pub mem_mhz: Option<u32>,
    pub fan_pct: Option<u32>,
}

/// Calls an NVML getter that writes one `c_uint`; None when it is missing or fails.
unsafe fn read_uint(lib: &Library, name: &[u8], dev: Dev) -> Option<u32> {
    let f = unsafe { lib.get::<unsafe extern "C" fn(Dev, *mut c_uint) -> i32>(name) }.ok()?;
    let mut v: c_uint = 0;
    (unsafe { f(dev, &mut v) } == 0).then_some(v)
}

/// Like `read_uint` for getters that also take an index (clock type or fan number).
unsafe fn read_uint_at(lib: &Library, name: &[u8], dev: Dev, at: c_uint) -> Option<u32> {
    let f = unsafe { lib.get::<unsafe extern "C" fn(Dev, c_uint, *mut c_uint) -> i32>(name) }.ok()?;
    let mut v: c_uint = 0;
    (unsafe { f(dev, at, &mut v) } == 0).then_some(v)
}

pub struct Nvml {
    lib: Library,
    dev: Dev,
}

// The device handle is an opaque NVML pointer, valid for the process and safe to use from any thread.
unsafe impl Send for Nvml {}

impl Nvml {
    /// None when there is no NVIDIA driver or no GPU 0.
    pub fn open() -> Option<Self> {
        unsafe {
            let lib = Library::load_with_flags("nvml.dll", LOAD_LIBRARY_SEARCH_SYSTEM32).ok()?;
            let init = lib.get::<unsafe extern "C" fn() -> i32>(b"nvmlInit_v2\0").ok()?;
            if init() != 0 {
                return None;
            }
            let by_index = lib.get::<unsafe extern "C" fn(c_uint, *mut Dev) -> i32>(b"nvmlDeviceGetHandleByIndex_v2\0").ok()?;
            let mut dev: Dev = std::ptr::null_mut();
            if by_index(0, &mut dev) != 0 {
                return None;
            }
            Some(Self { lib, dev })
        }
    }

    pub fn read(&self) -> Option<Gpu> {
        unsafe {
            let mut buf = [0 as c_char; 96];
            let name = self.lib.get::<unsafe extern "C" fn(Dev, *mut c_char, c_uint) -> i32>(b"nvmlDeviceGetName\0").ok()?;
            name(self.dev, buf.as_mut_ptr(), buf.len() as c_uint);
            let mut util = Util::default();
            let get_util = self.lib.get::<unsafe extern "C" fn(Dev, *mut Util) -> i32>(b"nvmlDeviceGetUtilizationRates\0").ok()?;
            let mut temp: c_uint = 0;
            let get_temp = self.lib.get::<unsafe extern "C" fn(Dev, c_uint, *mut c_uint) -> i32>(b"nvmlDeviceGetTemperature\0").ok()?;
            let mut mw: c_uint = 0;
            let get_power = self.lib.get::<unsafe extern "C" fn(Dev, *mut c_uint) -> i32>(b"nvmlDeviceGetPowerUsage\0").ok()?;
            let mut mem = Mem::default();
            let get_mem = self.lib.get::<unsafe extern "C" fn(Dev, *mut Mem) -> i32>(b"nvmlDeviceGetMemoryInfo\0").ok()?;
            if get_util(self.dev, &mut util) != 0 || get_temp(self.dev, 0, &mut temp) != 0 || get_mem(self.dev, &mut mem) != 0 {
                return None;
            }
            get_power(self.dev, &mut mw);
            let (mut lo, mut hi, mut stock, mut fans): (c_uint, c_uint, c_uint, c_uint) = (0, 0, 0, 0);
            if let Ok(f) = self.lib.get::<unsafe extern "C" fn(Dev, *mut c_uint, *mut c_uint) -> i32>(b"nvmlDeviceGetPowerManagementLimitConstraints\0") {
                f(self.dev, &mut lo, &mut hi);
            }
            if let Ok(f) = self.lib.get::<unsafe extern "C" fn(Dev, *mut c_uint) -> i32>(b"nvmlDeviceGetPowerManagementDefaultLimit\0") {
                f(self.dev, &mut stock);
            }
            if let Ok(f) = self.lib.get::<unsafe extern "C" fn(Dev, *mut c_uint) -> i32>(b"nvmlDeviceGetNumFans\0") {
                f(self.dev, &mut fans);
            }
            // NVML_CLOCK_GRAPHICS = 0, NVML_CLOCK_MEM = 2; a 0 MHz reading means "not reported".
            let core_mhz = read_uint_at(&self.lib, b"nvmlDeviceGetClockInfo\0", self.dev, 0).filter(|&m| m > 0);
            let mem_mhz = read_uint_at(&self.lib, b"nvmlDeviceGetClockInfo\0", self.dev, 2).filter(|&m| m > 0);
            let (fan_pct, fan_auto) = if fans > 0 {
                // Fan control policy: 0 = the driver's automatic curve, 1 = manual.
                let policy = read_uint_at(&self.lib, b"nvmlDeviceGetFanControlPolicy_v2\0", self.dev, 0);
                (read_uint_at(&self.lib, b"nvmlDeviceGetFanSpeed_v2\0", self.dev, 0), policy.map(|p| p == 0))
            } else {
                (None, None)
            };
            let limit_w = read_uint(&self.lib, b"nvmlDeviceGetPowerManagementLimit\0", self.dev).map(|mw| mw / 1000);
            Some(Gpu {
                name: CStr::from_ptr(buf.as_ptr()).to_string_lossy().into_owned(),
                util: util.gpu,
                temp_c: temp,
                watts: f64::from(mw) / 1000.0,
                vram_used: mem.used,
                vram_total: mem.total,
                limit_min_w: lo / 1000,
                limit_max_w: hi / 1000,
                limit_default_w: stock / 1000,
                fans,
                limit_w,
                fan_auto,
                core_mhz,
                mem_mhz,
                fan_pct,
            })
        }
    }
}
