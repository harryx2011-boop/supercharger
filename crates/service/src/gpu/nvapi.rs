//! Undocumented NVAPI V/F-curve calls for GPU 0, loaded from System32 only (R16).
//!
//! Function ids, buffer sizes and offsets come from simple-nvidia-undervolt (MIT, Copyright (c)
//! vuplea, github.com/vuplea/simple-nvidia-undervolt, src/NvApi.cs), cross-checked against the
//! Turing row of green-curve (MIT, Copyright (c) 2026 aufkrawall, source/vf_backends.cpp). The
//! read side is the same as `app/src-tauri/src/curve.rs`; the service adds ClkVfPointsSetControl.

use libloading::os::windows::{Library, LOAD_LIBRARY_SEARCH_SYSTEM32};
use std::ffi::c_void;
use std::sync::OnceLock;

type Status = i32;
type Gpu = *mut c_void;
type QueryInterface = unsafe extern "C" fn(u32) -> *mut c_void;
type GpuBufFn = unsafe extern "C" fn(Gpu, *mut u8) -> Status;

// NvApi.cs: ID_Initialize, ID_EnumPhysicalGPUs, ID_GPU_GetClockBoostMask (ClkVfPointsGetInfo),
// ID_GPU_GetVfCurveStatus, ID_GPU_GetClockBoostTable (GetControl), ID_GPU_SetClockBoostTable
// (SetControl). green-curve's Turing row lists the same four curve ids.
const ID_INITIALIZE: u32 = 0x0150_E828;
const ID_ENUM_PHYSICAL_GPUS: u32 = 0xE5AC_921F;
const ID_VF_POINTS_GET_INFO: u32 = 0x507B_4B59;
const ID_VF_POINTS_GET_STATUS: u32 = 0x2153_7AD4;
const ID_VF_POINTS_GET_CONTROL: u32 = 0x23F1_B133;
const ID_VF_POINTS_SET_CONTROL: u32 = 0x0733_E009;

// Version-1 sizes: NvApi.cs CLOCK_MASKS_SIZE, StatusCurveSize, CONTROL_TABLE_SIZE;
// green-curve 0x182C, 0x1C28, 0x2420.
const INFO_SIZE: usize = 6188;
const STATUS_SIZE: usize = 7208;
pub const CONTROL_SIZE: usize = 9248;
/// The request mask: 32 bytes after the version word (NvApi.cs VfPointsMaskBytes).
const MASK_BYTES: usize = 32;
/// Room past the claimed size, so a larger driver struct lands in our padding (NvApi.cs ReadRaw).
const SLACK: usize = 4096;

// Status entries (NvApi.cs StatusEntryBase/Stride/TypeOffset/VoltOffset): base 0x40, stride 28,
// domain at +0x04 (0 = core), uV at +0x0C. Core voltage band: MinCoreVoltUv..MaxCoreVoltUv.
const STATUS_BASE: usize = 0x40;
const STATUS_STRIDE: usize = 28;
const MIN_UV: u32 = 300_000;
const MAX_UV: u32 = 1_300_000;

/// A driver buffer in u32 storage, so it is 4-byte aligned.
pub struct Buf(Vec<u32>);

impl Buf {
    fn new(size: usize, mask: Option<&[u8]>) -> Self {
        let mut b = Buf(vec![0; (size + SLACK) / 4]);
        b.stamp(size, mask);
        b
    }

    /// NVAPI version word, `size | (1 << 16)` (NvApi.cs MakeVersion), then the mask.
    fn stamp(&mut self, size: usize, mask: Option<&[u8]>) {
        let bytes = self.bytes_mut();
        bytes[..4].copy_from_slice(&(size as u32 | (1 << 16)).to_le_bytes());
        if let Some(m) = mask {
            bytes[4..4 + m.len()].copy_from_slice(m);
        }
    }

    pub fn bytes(&self) -> &[u8] {
        unsafe { std::slice::from_raw_parts(self.0.as_ptr().cast(), self.0.len() * 4) }
    }

    pub fn bytes_mut(&mut self) -> &mut [u8] {
        unsafe { std::slice::from_raw_parts_mut(self.0.as_mut_ptr().cast(), self.0.len() * 4) }
    }
}

fn rd_u32(b: &[u8], at: usize) -> u32 {
    b.get(at..at + 4).and_then(|s| s.try_into().ok()).map_or(0, u32::from_le_bytes)
}

/// Core anchor voltages in curve order: core domain, in band, strictly ascending, mask bit set.
/// The stop rules of NvApi.cs GetVfCurve, as in the app's `parse_points`.
pub fn parse_anchors(mask: &[u8], status: &[u8]) -> Vec<u32> {
    let mut out: Vec<u32> = Vec::new();
    for i in 0.. {
        let e = STATUS_BASE + i * STATUS_STRIDE;
        let in_mask = mask.get(i / 8).is_some_and(|m| m & (1 << (i % 8)) != 0);
        if e + STATUS_STRIDE > STATUS_SIZE || !in_mask || rd_u32(status, e + 4) != 0 {
            break;
        }
        let uv = rd_u32(status, e + 12);
        if !(MIN_UV..=MAX_UV).contains(&uv) || out.last().is_some_and(|&p| uv <= p) {
            break;
        }
        out.push(uv);
    }
    out
}

pub struct NvApi {
    qi: QueryInterface,
    gpu: Gpu,
    /// How many physical GPUs NVAPI enumerates; writes need exactly one (see `gpu::one_gpu`).
    pub count: u32,
    _lib: Library,
}

// The GPU handle is an opaque driver pointer, valid for the process.
unsafe impl Send for NvApi {}
unsafe impl Sync for NvApi {}

static NVAPI: OnceLock<Option<NvApi>> = OnceLock::new();

pub fn get() -> Option<&'static NvApi> {
    NVAPI.get_or_init(open).as_ref()
}

fn open() -> Option<NvApi> {
    unsafe {
        let lib = Library::load_with_flags("nvapi64.dll", LOAD_LIBRARY_SEARCH_SYSTEM32).ok()?;
        let qi = *lib.get::<QueryInterface>(b"nvapi_QueryInterface\0").ok()?;
        let func = |id| Some(qi(id)).filter(|p| !p.is_null());
        let init: unsafe extern "C" fn() -> Status = std::mem::transmute(func(ID_INITIALIZE)?);
        if init() != 0 {
            return None;
        }
        let enum_gpus: unsafe extern "C" fn(*mut Gpu, *mut u32) -> Status = std::mem::transmute(func(ID_ENUM_PHYSICAL_GPUS)?);
        let mut handles = [std::ptr::null_mut::<c_void>(); 64]; // NVAPI_MAX_PHYSICAL_GPUS
        let mut count = 0u32;
        (enum_gpus(handles.as_mut_ptr(), &mut count) == 0 && count > 0).then_some(NvApi { qi, gpu: handles[0], count, _lib: lib })
    }
}

impl NvApi {
    fn call(&self, id: u32, buf: &mut Buf) -> Result<(), String> {
        let p = unsafe { (self.qi)(id) };
        if p.is_null() {
            return Err(format!("NVAPI 0x{id:08X} is not in this driver"));
        }
        let f: GpuBufFn = unsafe { std::mem::transmute(p) };
        match unsafe { f(self.gpu, buf.bytes_mut().as_mut_ptr()) } {
            0 => Ok(()),
            s => Err(format!("NVAPI 0x{id:08X}: status {s}")),
        }
    }

    /// The card's own point mask; the status and control calls refuse slots it lacks (NvApi.cs GetVfPointsMask).
    pub fn mask(&self) -> Result<Vec<u8>, String> {
        let mut b = Buf::new(INFO_SIZE, None);
        self.call(ID_VF_POINTS_GET_INFO, &mut b)?;
        Ok(b.bytes()[4..4 + MASK_BYTES].to_vec())
    }

    pub fn anchors(&self, mask: &[u8]) -> Result<Vec<u32>, String> {
        let mut b = Buf::new(STATUS_SIZE, Some(mask));
        self.call(ID_VF_POINTS_GET_STATUS, &mut b)?;
        Ok(parse_anchors(mask, b.bytes()))
    }

    pub fn control(&self, mask: &[u8]) -> Result<Buf, String> {
        let mut b = Buf::new(CONTROL_SIZE, Some(mask));
        self.call(ID_VF_POINTS_GET_CONTROL, &mut b)?;
        Ok(b)
    }

    /// Writes a control buffer read with `control` and then edited: a read-modify-write, so the
    /// reserved fields round-trip. Version and mask are stamped again first (NvApi.cs SetCurveFreqDeltasKhz).
    pub fn set_control(&self, buf: &mut Buf, mask: &[u8]) -> Result<(), String> {
        buf.stamp(CONTROL_SIZE, Some(mask));
        self.call(ID_VF_POINTS_SET_CONTROL, buf)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn put(b: &mut [u8], at: usize, v: u32) {
        b[at..at + 4].copy_from_slice(&v.to_le_bytes());
    }

    #[test]
    fn anchors_stop_at_the_memory_domain_and_the_version_word_matches_green_curve() {
        let mut st = vec![0u8; STATUS_SIZE];
        for (i, uv) in [700_000, 712_500, 725_000].into_iter().enumerate() {
            put(&mut st, STATUS_BASE + i * STATUS_STRIDE + 12, uv);
        }
        put(&mut st, STATUS_BASE + 3 * STATUS_STRIDE + 4, 1);
        put(&mut st, STATUS_BASE + 3 * STATUS_STRIDE + 12, 800_000);
        assert_eq!(parse_anchors(&[0xFF; MASK_BYTES], &st), [700_000, 712_500, 725_000]);
        assert_eq!(parse_anchors(&[0b011; 1], &st), [700_000, 712_500], "mask bit 2 clear");
        assert_eq!(&Buf::new(CONTROL_SIZE, None).bytes()[..4], &0x0001_2420u32.to_le_bytes());
    }
}
