//! NVML for GPU 0, loaded once from System32 only (threat model R16, T10), as `spikes/nvml` does.
//! Every getter returns None when the driver lacks the call or the call fails. The setters are
//! only reached from the GPU write verbs, which need a High-integrity client (threat model R12).

use libloading::os::windows::{Library, LOAD_LIBRARY_SEARCH_SYSTEM32};
use std::ffi::{c_uint, c_void};
use std::sync::OnceLock;

type Dev = *mut c_void;
const OK: c_uint = 0;

pub struct Nvml {
    lib: Library,
    dev: Dev,
    /// How many NVIDIA GPUs NVML sees; writes need exactly one (see `gpu::one_gpu`).
    pub count: u32,
}

// The device handle is an opaque NVML pointer, valid for the process; NVML is thread-safe.
unsafe impl Send for Nvml {}
unsafe impl Sync for Nvml {}

static NVML: OnceLock<Option<Nvml>> = OnceLock::new();

/// GPU 0, or None without an NVIDIA driver.
pub fn get() -> Option<&'static Nvml> {
    NVML.get_or_init(open).as_ref()
}

fn open() -> Option<Nvml> {
    unsafe {
        let lib = Library::load_with_flags("nvml.dll", LOAD_LIBRARY_SEARCH_SYSTEM32).ok()?;
        let init = *lib.get::<unsafe extern "C" fn() -> c_uint>(b"nvmlInit_v2\0").ok()?;
        if init() != OK {
            return None;
        }
        let by_index = *lib.get::<unsafe extern "C" fn(c_uint, *mut Dev) -> c_uint>(b"nvmlDeviceGetHandleByIndex_v2\0").ok()?;
        let mut dev: Dev = std::ptr::null_mut();
        if by_index(0, &mut dev) != OK {
            return None;
        }
        let mut count = 0;
        if let Ok(f) = lib.get::<unsafe extern "C" fn(*mut c_uint) -> c_uint>(b"nvmlDeviceGetCount_v2\0") {
            f(&mut count);
        }
        Some(Nvml { lib, dev, count })
    }
}

#[repr(C)]
#[derive(Default)]
struct Utilization {
    gpu: c_uint,
    memory: c_uint,
}

impl Nvml {
    /// # Safety
    /// `T` must be the exact C signature NVML exports under `name`.
    unsafe fn sym<T: Copy>(&self, name: &str) -> Option<T> {
        self.lib.get::<T>(format!("{name}\0").as_bytes()).ok().map(|s| *s)
    }

    /// `name(device, *mut uint)`.
    fn read_u32(&self, name: &str) -> Option<u32> {
        unsafe {
            let f = self.sym::<unsafe extern "C" fn(Dev, *mut c_uint) -> c_uint>(name)?;
            let mut v = 0;
            (f(self.dev, &mut v) == OK).then_some(v)
        }
    }

    pub fn util_pct(&self) -> Option<u32> {
        unsafe {
            let f = self.sym::<unsafe extern "C" fn(Dev, *mut Utilization) -> c_uint>("nvmlDeviceGetUtilizationRates")?;
            let mut u = Utilization::default();
            (f(self.dev, &mut u) == OK).then_some(u.gpu)
        }
    }

    /// NVML_TEMPERATURE_GPU (sensor 0), degrees C.
    pub fn temp_c(&self) -> Option<u32> {
        unsafe {
            let f = self.sym::<unsafe extern "C" fn(Dev, c_uint, *mut c_uint) -> c_uint>("nvmlDeviceGetTemperature")?;
            let mut t = 0;
            (f(self.dev, 0, &mut t) == OK).then_some(t)
        }
    }

    pub fn power_mw(&self) -> Option<u32> {
        self.read_u32("nvmlDeviceGetPowerUsage")
    }

    /// `name(device, *mut uint, *mut uint)`.
    fn read_pair(&self, name: &str) -> Option<(u32, u32)> {
        unsafe {
            let f = self.sym::<unsafe extern "C" fn(Dev, *mut c_uint, *mut c_uint) -> c_uint>(name)?;
            let (mut a, mut b) = (0, 0);
            (f(self.dev, &mut a, &mut b) == OK).then_some((a, b))
        }
    }

    /// `name(device, uint, ...)` setters; the error names the call and NVML's code.
    fn done(name: &str, r: c_uint) -> Result<(), String> {
        if r == OK {
            Ok(())
        } else {
            Err(format!("{name}: NVML error {r}"))
        }
    }

    pub fn power_limit_mw(&self) -> Option<u32> {
        self.read_u32("nvmlDeviceGetPowerManagementLimit")
    }

    pub fn power_default_mw(&self) -> Option<u32> {
        self.read_u32("nvmlDeviceGetPowerManagementDefaultLimit")
    }

    /// (min, max) in mW.
    pub fn power_range_mw(&self) -> Option<(u32, u32)> {
        self.read_pair("nvmlDeviceGetPowerManagementLimitConstraints")
    }

    pub fn set_power_limit_mw(&self, mw: u32) -> Result<(), String> {
        let name = "nvmlDeviceSetPowerManagementLimit";
        unsafe {
            let f = self.sym::<unsafe extern "C" fn(Dev, c_uint) -> c_uint>(name).ok_or(name)?;
            Self::done(name, f(self.dev, mw))
        }
    }

    /// The P0 offset and its range for `CLOCK_GRAPHICS` or `CLOCK_MEM` (ADR 0001).
    pub fn clock_offset(&self, clock_type: u32) -> Option<ClockOffset> {
        unsafe {
            let f = self.sym::<unsafe extern "C" fn(Dev, *mut ClockOffset) -> c_uint>("nvmlDeviceGetClockOffsets")?;
            let mut o = ClockOffset::new(clock_type, 0);
            (f(self.dev, &mut o) == OK).then_some(o)
        }
    }

    pub fn set_clock_offset(&self, clock_type: u32, mhz: i32) -> Result<(), String> {
        let name = "nvmlDeviceSetClockOffsets";
        unsafe {
            let f = self.sym::<unsafe extern "C" fn(Dev, *mut ClockOffset) -> c_uint>(name).ok_or(name)?;
            Self::done(name, f(self.dev, &mut ClockOffset::new(clock_type, mhz)))
        }
    }

    pub fn fan_count(&self) -> u32 {
        self.read_u32("nvmlDeviceGetNumFans").unwrap_or(0)
    }

    /// (min, max) percent the driver allows for a manual fan speed.
    pub fn fan_range(&self) -> Option<(u32, u32)> {
        self.read_pair("nvmlDeviceGetMinMaxFanSpeed")
    }

    pub fn set_fan_pct(&self, fan: u32, pct: u32) -> Result<(), String> {
        let name = "nvmlDeviceSetFanSpeed_v2";
        unsafe {
            let f = self.sym::<unsafe extern "C" fn(Dev, c_uint, c_uint) -> c_uint>(name).ok_or(name)?;
            Self::done(name, f(self.dev, fan, pct))
        }
    }

    /// Hands the fan back to the driver's own curve.
    pub fn fan_to_driver(&self, fan: u32) -> Result<(), String> {
        let name = "nvmlDeviceSetDefaultFanSpeed_v2";
        unsafe {
            let f = self.sym::<unsafe extern "C" fn(Dev, c_uint) -> c_uint>(name).ok_or(name)?;
            Self::done(name, f(self.dev, fan))
        }
    }

    /// Current clock in MHz for `CLOCK_GRAPHICS` or `CLOCK_MEM`.
    pub fn clock_mhz(&self, clock_type: u32) -> Option<u32> {
        unsafe {
            let f = self.sym::<unsafe extern "C" fn(Dev, c_uint, *mut c_uint) -> c_uint>("nvmlDeviceGetClockInfo")?;
            let mut mhz = 0;
            (f(self.dev, clock_type, &mut mhz) == OK).then_some(mhz)
        }
    }

    /// The `nvmlClocksEventReason*` bits: why the clocks are below their maximum right now.
    pub fn throttle_reasons(&self) -> Option<u64> {
        unsafe {
            type F = unsafe extern "C" fn(Dev, *mut u64) -> c_uint;
            let f = self.sym::<F>("nvmlDeviceGetCurrentClocksEventReasons").or_else(|| self.sym::<F>("nvmlDeviceGetCurrentClocksThrottleReasons"))?;
            let mut bits = 0;
            (f(self.dev, &mut bits) == OK).then_some(bits)
        }
    }

    /// (pid, highest SM %) for each process sampled since `since_us` (unix microseconds; 0 = all
    /// it buffered). Empty when the driver keeps no per-process samples.
    pub fn process_util(&self, since_us: u64) -> Vec<(u32, u32)> {
        unsafe {
            type F = unsafe extern "C" fn(Dev, *mut ProcessSample, *mut c_uint, u64) -> c_uint;
            let Some(f) = self.sym::<F>("nvmlDeviceGetProcessUtilization") else { return vec![] };
            let mut count = 0;
            // NVML_ERROR_INSUFFICIENT_SIZE (7) with the count is the expected first answer.
            if f(self.dev, std::ptr::null_mut(), &mut count, since_us) != 7 || count == 0 {
                return vec![];
            }
            let mut buf = vec![ProcessSample::default(); count as usize];
            if f(self.dev, buf.as_mut_ptr(), &mut count, since_us) != OK {
                return vec![];
            }
            buf.truncate(count as usize);
            let mut out: Vec<(u32, u32)> = Vec::with_capacity(buf.len());
            for s in &buf {
                match out.iter_mut().find(|(pid, _)| *pid == s.pid) {
                    Some(o) => o.1 = o.1.max(s.sm_util.min(100)),
                    None => out.push((s.pid, s.sm_util.min(100))),
                }
            }
            out
        }
    }

    /// NVML_FAN_POLICY_MANUAL is 1; 0 is the driver's temperature-controlled policy.
    pub fn fan_manual(&self, fan: u32) -> Option<bool> {
        unsafe {
            let f = self.sym::<unsafe extern "C" fn(Dev, c_uint, *mut c_uint) -> c_uint>("nvmlDeviceGetFanControlPolicy_v2")?;
            let mut policy = 0;
            (f(self.dev, fan, &mut policy) == OK).then_some(policy == 1)
        }
    }
}

/// nvmlProcessUtilizationSample_t.
#[repr(C)]
#[derive(Debug, Default, Clone, Copy)]
struct ProcessSample {
    pid: c_uint,
    time_stamp: u64,
    sm_util: c_uint,
    mem_util: c_uint,
    enc_util: c_uint,
    dec_util: c_uint,
}

pub const CLOCK_GRAPHICS: u32 = 0;
pub const CLOCK_MEM: u32 = 2;

/// nvmlClockOffset_v1 (spikes/nvml): version, type, pstate, offset, min, max. Pstate 0 = P0.
#[repr(C)]
#[derive(Debug, Default, Clone, Copy)]
pub struct ClockOffset {
    version: c_uint,
    clock_type: c_uint,
    pstate: c_uint,
    pub offset_mhz: i32,
    pub min_mhz: i32,
    pub max_mhz: i32,
}

impl ClockOffset {
    /// NVML_STRUCT_VERSION(ClockOffset, 1): the struct size with the version in the top byte.
    fn new(clock_type: u32, offset_mhz: i32) -> Self {
        Self { version: size_of::<Self>() as c_uint | (1 << 24), clock_type, offset_mhz, ..Self::default() }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn live_reads_are_plausible_when_a_gpu_is_present() {
        let Some(n) = super::get() else { return println!("no NVIDIA GPU here") };
        let (util, temp, mw) = (n.util_pct(), n.temp_c(), n.power_mw());
        assert!(util.is_some_and(|u| u <= 100), "{util:?}");
        assert!(temp.is_some_and(|t| (1..120).contains(&t)), "{temp:?}");
        println!("gpu {util:?}% {temp:?} C {mw:?} mW");
    }

    #[test]
    fn live_clock_reasons_and_process_use_when_a_gpu_is_present() {
        let Some(n) = super::get() else { return println!("no NVIDIA GPU here") };
        let clock = n.clock_mhz(super::CLOCK_GRAPHICS);
        assert!(clock.is_some_and(|c| (1..5_000).contains(&c)), "{clock:?}");
        let reasons = n.throttle_reasons();
        assert!(reasons.is_some(), "every driver since R418 answers clock event reasons");
        let procs = n.process_util(0);
        assert!(procs.iter().all(|&(pid, pct)| pid > 0 && pct <= 100), "{procs:?}");
        assert!(procs.iter().enumerate().all(|(i, a)| procs[..i].iter().all(|b| b.0 != a.0)), "one row per process: {procs:?}");
        println!("clock {clock:?} MHz, reasons {reasons:?}, {} processes on the GPU", procs.len());
    }
}
