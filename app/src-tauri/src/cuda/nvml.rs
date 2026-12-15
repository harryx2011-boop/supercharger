//! Driver and CUDA versions and compute capability from NVML (plan Q91), loaded from System32
//! only, like `gpu.rs` (review R16). Its own short init/shutdown pair; NVML counts them.

use libloading::os::windows::{Library, LOAD_LIBRARY_SEARCH_SYSTEM32};
use std::ffi::{c_char, c_int, c_uint, c_void, CStr};

type Dev = *mut c_void;

#[derive(Debug, Default, PartialEq)]
pub struct Info {
    pub gpu_name: Option<String>,
    pub driver: Option<String>,
    pub cuda_version: Option<String>,
    pub compute_capability: Option<String>,
}

/// NVML's CUDA driver version number (12080) as "12.8".
pub fn cuda_version(v: i32) -> String {
    format!("{}.{}", v / 1000, (v % 1000) / 10)
}

unsafe fn text(lib: &Library, name: &[u8]) -> Option<String> {
    let f = unsafe { lib.get::<unsafe extern "C" fn(*mut c_char, c_uint) -> i32>(name) }.ok()?;
    let mut buf = [0 as c_char; 96];
    (unsafe { f(buf.as_mut_ptr(), buf.len() as c_uint) } == 0).then(|| unsafe { CStr::from_ptr(buf.as_ptr()) }.to_string_lossy().into_owned())
}

/// Everything NVML knows of the four; all None without an NVIDIA driver.
pub fn read() -> Info {
    let mut info = Info::default();
    unsafe {
        let Ok(lib) = Library::load_with_flags("nvml.dll", LOAD_LIBRARY_SEARCH_SYSTEM32) else { return info };
        let Ok(init) = lib.get::<unsafe extern "C" fn() -> i32>(b"nvmlInit_v2\0") else { return info };
        if init() != 0 {
            return info;
        }
        info.driver = text(&lib, b"nvmlSystemGetDriverVersion\0");
        for name in [&b"nvmlSystemGetCudaDriverVersion_v2\0"[..], b"nvmlSystemGetCudaDriverVersion\0"] {
            let mut v: c_int = 0;
            if let Ok(f) = lib.get::<unsafe extern "C" fn(*mut c_int) -> i32>(name)
                && f(&mut v) == 0
                && v > 0
            {
                info.cuda_version = Some(cuda_version(v));
                break;
            }
        }
        let mut dev: Dev = std::ptr::null_mut();
        let by_index = lib.get::<unsafe extern "C" fn(c_uint, *mut Dev) -> i32>(b"nvmlDeviceGetHandleByIndex_v2\0");
        if by_index.is_ok_and(|f| f(0, &mut dev) == 0) {
            if let Ok(f) = lib.get::<unsafe extern "C" fn(Dev, *mut c_char, c_uint) -> i32>(b"nvmlDeviceGetName\0") {
                let mut buf = [0 as c_char; 96];
                if f(dev, buf.as_mut_ptr(), buf.len() as c_uint) == 0 {
                    info.gpu_name = Some(CStr::from_ptr(buf.as_ptr()).to_string_lossy().into_owned());
                }
            }
            if let Ok(f) = lib.get::<unsafe extern "C" fn(Dev, *mut c_int, *mut c_int) -> i32>(b"nvmlDeviceGetCudaComputeCapability\0") {
                let (mut major, mut minor) = (0, 0);
                if f(dev, &mut major, &mut minor) == 0 {
                    info.compute_capability = Some(format!("{major}.{minor}"));
                }
            }
        }
        if let Ok(f) = lib.get::<unsafe extern "C" fn() -> i32>(b"nvmlShutdown\0") {
            f();
        }
    }
    info
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cuda_driver_numbers_read_as_major_minor() {
        assert_eq!(cuda_version(12080), "12.8");
        assert_eq!(cuda_version(13000), "13.0");
        assert_eq!(cuda_version(11040), "11.4");
    }
}
