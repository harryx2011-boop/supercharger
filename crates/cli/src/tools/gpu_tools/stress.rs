//! GPU stress (plan Q92), unelevated: a CUDA kernel through the driver API (nvcuda.dll from
//! System32, no toolkit) runs four chaotic FMA chains per thread, `x = x*x - 1.9`, which stay in
//! [-1.9, 1.9] and turn any wrong bit into a different result. Each launch is checked two ways:
//! every value against the previous check, and one value against the same math on the CPU (IEEE
//! FMA gives the same bits). Launches are sized to about 60 ms, far below the 2 s Windows TDR.
// ponytail: NVIDIA only (CUDA), like every other GPU tool here; a wgpu path would cover other cards.

use libloading::os::windows::{Library, LOAD_LIBRARY_SEARCH_SYSTEM32};
use std::ffi::{c_char, c_void};
use std::time::{Duration, Instant};

const C: f32 = -1.9;
const THREADS: u32 = 256;
const BLOCKS: u32 = 4096;
const N: usize = (THREADS * BLOCKS) as usize;
const TARGET: Duration = Duration::from_millis(60);
/// Launches queued per check once sized: about half a second of work.
const BATCH: u32 = 8;

/// `x = fma(x, x, -1.9)`, four chains, summed in order; -1.9f32 is 0xBFF33333, 2^-20 is 0x35800000.
const PTX: &str = "
.version 6.0
.target sm_50
.address_size 64
.visible .entry burn(.param .u64 out, .param .u32 iters)
{
    .reg .pred %p;
    .reg .b32 %r<6>;
    .reg .f32 %f<6>;
    .reg .b64 %rd<4>;
    ld.param.u64 %rd1, [out];
    cvta.to.global.u64 %rd1, %rd1;
    ld.param.u32 %r1, [iters];
    mov.u32 %r2, %ctaid.x;
    mov.u32 %r3, %ntid.x;
    mov.u32 %r4, %tid.x;
    mad.lo.u32 %r5, %r2, %r3, %r4;
    cvt.rn.f32.u32 %f1, %r5;
    mul.rn.f32 %f1, %f1, 0f35800000;
    add.rn.f32 %f2, %f1, 0f3E800000;
    add.rn.f32 %f3, %f1, 0f3F000000;
    add.rn.f32 %f4, %f1, 0f3F400000;
LOOP:
    fma.rn.f32 %f1, %f1, %f1, 0fBFF33333;
    fma.rn.f32 %f2, %f2, %f2, 0fBFF33333;
    fma.rn.f32 %f3, %f3, %f3, 0fBFF33333;
    fma.rn.f32 %f4, %f4, %f4, 0fBFF33333;
    sub.u32 %r1, %r1, 1;
    setp.ne.u32 %p, %r1, 0;
    @%p bra LOOP;
    add.rn.f32 %f5, %f1, %f2;
    add.rn.f32 %f5, %f5, %f3;
    add.rn.f32 %f5, %f5, %f4;
    mul.wide.u32 %rd2, %r5, 4;
    add.u64 %rd3, %rd1, %rd2;
    st.global.f32 [%rd3], %f5;
    ret;
}
\0";

/// What thread `gid` computes, on the CPU.
pub fn reference(gid: u32, iters: u32) -> f32 {
    let base = gid as f32 * f32::from_bits(0x3580_0000);
    let mut x = [base, base + 0.25, base + 0.5, base + 0.75];
    for _ in 0..iters {
        for v in &mut x {
            *v = v.mul_add(*v, C);
        }
    }
    x[0] + x[1] + x[2] + x[3]
}

/// Once a second while the stress runs.
#[derive(Debug, Clone, Copy)]
pub struct Tick {
    pub elapsed_s: u32,
    pub errors: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct End {
    /// No wrong result and no device loss (TDR) for the whole run.
    pub stable: bool,
    pub errors: u64,
    /// `tick` asked to stop before the time was up.
    pub stopped: bool,
    pub message: Option<String>,
}

type R = i32;
type Ctx = *mut c_void;
type Launch = unsafe extern "C" fn(*mut c_void, u32, u32, u32, u32, u32, u32, u32, *mut c_void, *mut *mut c_void, *mut *mut c_void) -> R;

struct Cuda {
    lib: Library,
    ctx: Ctx,
}

impl Cuda {
    fn sym<T: Copy>(&self, name: &str) -> Result<T, String> {
        unsafe { self.lib.get::<T>(name.as_bytes()).map(|s| *s).map_err(|_| format!("{} is missing from nvcuda.dll", name.trim_end_matches('\0'))) }
    }
}

impl Drop for Cuda {
    /// Destroying the context frees the module and the buffer with it.
    fn drop(&mut self) {
        if let (false, Ok(destroy)) = (self.ctx.is_null(), self.sym::<unsafe extern "C" fn(Ctx) -> R>("cuCtxDestroy_v2\0")) {
            unsafe { destroy(self.ctx) };
        }
    }
}

fn check(what: &str, r: R) -> Result<(), String> {
    if r == 0 { Ok(()) } else { Err(format!("{what} failed (CUDA error {r})")) }
}

/// Loads CUDA, the kernel and a result buffer on GPU 0.
fn setup(cu: &mut Cuda) -> Result<(*mut c_void, u64), String> {
    unsafe {
        check("cuInit", cu.sym::<unsafe extern "C" fn(u32) -> R>("cuInit\0")?(0))?;
        let mut dev = 0i32;
        check("cuDeviceGet", cu.sym::<unsafe extern "C" fn(*mut i32, i32) -> R>("cuDeviceGet\0")?(&mut dev, 0))?;
        check("cuCtxCreate", cu.sym::<unsafe extern "C" fn(*mut Ctx, u32, i32) -> R>("cuCtxCreate_v2\0")?(&mut cu.ctx, 0, dev))?;
        let mut module: *mut c_void = std::ptr::null_mut();
        let load = cu.sym::<unsafe extern "C" fn(*mut *mut c_void, *const c_void) -> R>("cuModuleLoadData\0")?;
        check("cuModuleLoadData", load(&mut module, PTX.as_ptr().cast()))?;
        let mut func: *mut c_void = std::ptr::null_mut();
        let get_fn = cu.sym::<unsafe extern "C" fn(*mut *mut c_void, *mut c_void, *const c_char) -> R>("cuModuleGetFunction\0")?;
        check("cuModuleGetFunction", get_fn(&mut func, module, c"burn".as_ptr()))?;
        let mut buf = 0u64;
        check("cuMemAlloc", cu.sym::<unsafe extern "C" fn(*mut u64, usize) -> R>("cuMemAlloc_v2\0")?(&mut buf, N * 4))?;
        Ok((func, buf))
    }
}

/// Runs the load for `seconds`. `tick` gets each whole second and returns false to stop.
/// `Err` only when CUDA could not start; a failure mid-run is an unstable `End`.
pub fn run(seconds: u32, mut tick: impl FnMut(&Tick) -> bool) -> Result<End, String> {
    let lib = unsafe { Library::load_with_flags("nvcuda.dll", LOAD_LIBRARY_SEARCH_SYSTEM32) }.map_err(|e| format!("no CUDA driver: {e}"))?;
    let mut cu = Cuda { lib, ctx: std::ptr::null_mut() };
    let (func, buf) = setup(&mut cu)?;
    let launch = cu.sym::<Launch>("cuLaunchKernel\0")?;
    let sync = cu.sym::<unsafe extern "C" fn() -> R>("cuCtxSynchronize\0")?;
    let copy = cu.sym::<unsafe extern "C" fn(*mut c_void, u64, usize) -> R>("cuMemcpyDtoH_v2\0")?;

    let (mut iters, mut calibrating) = (1024u32, true);
    let (mut now, mut prev) = (vec![0f32; N], Vec::<f32>::new());
    let (mut errors, mut launches) = (0u64, 0u64);
    let (start, mut next_tick) = (Instant::now(), 1u32);
    while start.elapsed() < Duration::from_secs(u64::from(seconds)) {
        let t = Instant::now();
        let (mut buf_arg, mut iters_arg) = (buf, iters);
        let mut params = [(&raw mut buf_arg).cast::<c_void>(), (&raw mut iters_arg).cast::<c_void>()];
        // Once sized, queue BATCH launches per check so the card never idles while the CPU checks.
        let batch = if calibrating { 1 } else { BATCH };
        let r = unsafe {
            let mut e = 0;
            for _ in 0..batch {
                e = launch(func, BLOCKS, 1, 1, THREADS, 1, 1, 0, std::ptr::null_mut(), params.as_mut_ptr(), std::ptr::null_mut());
                if e != 0 {
                    break;
                }
            }
            if e == 0 {
                e = sync();
            }
            if e == 0 { copy(now.as_mut_ptr().cast(), buf, N * 4) } else { e }
        };
        if r != 0 {
            let message = format!("the GPU stopped responding after {} s (CUDA error {r}); the driver may have reset it", start.elapsed().as_secs());
            return Ok(End { stable: false, errors, stopped: false, message: Some(message) });
        }
        let took = t.elapsed() / batch;
        if prev.len() == N {
            errors += now.iter().zip(&prev).filter(|(a, b)| a.to_bits() != b.to_bits()).count() as u64;
        }
        let gid = (launches.wrapping_mul(2_654_435_761) % N as u64) as u32;
        errors += u64::from(now[gid as usize].to_bits() != reference(gid, iters).to_bits());
        launches += 1;
        // Size launches toward TARGET first (at most 8x a step), then keep the size so each launch
        // can be compared with the one before.
        let ratio = (TARGET.as_secs_f64() / took.as_secs_f64().max(1e-4)).min(8.0);
        if calibrating && !(0.5..=2.0).contains(&ratio) && launches < 8 {
            iters = (f64::from(iters) * ratio).clamp(1024.0, 4_194_304.0) as u32;
        } else {
            calibrating = false;
            std::mem::swap(&mut prev, &mut now);
            now.resize(N, 0.0);
        }
        while next_tick <= seconds && start.elapsed() >= Duration::from_secs(u64::from(next_tick)) {
            if !tick(&Tick { elapsed_s: next_tick, errors }) {
                return Ok(End { stable: errors == 0, errors, stopped: true, message: Some(format!("stopped after {next_tick} s")) });
            }
            next_tick += 1;
        }
    }
    let message = (errors > 0).then(|| format!("{errors} wrong results: the card is not stable at these settings"));
    Ok(End { stable: errors == 0, errors, stopped: false, message })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_ptx_constants_are_the_cpu_constants() {
        assert_eq!(f32::from_bits(0xBFF3_3333), C);
        assert_eq!(f32::from_bits(0x3580_0000), 1.0 / 1_048_576.0);
        assert!(PTX.contains("0f35800000") && PTX.contains("0fBFF33333"));
        assert_eq!([0x3E80_0000, 0x3F00_0000, 0x3F40_0000].map(f32::from_bits), [0.25, 0.5, 0.75]);
        assert!(PTX.ends_with('\0') && PTX.contains(".entry burn"));
    }

    #[test]
    fn the_chains_stay_bounded_and_repeat_exactly() {
        for gid in [0, 1, 12345, N as u32 - 1] {
            let v = reference(gid, 10_000);
            assert!(v.is_finite() && v.abs() <= 4.0 * 1.9, "{gid}: {v}");
            assert_eq!(v.to_bits(), reference(gid, 10_000).to_bits());
        }
        assert_ne!(reference(7, 1000).to_bits(), reference(8, 1000).to_bits(), "neighbours diverge");
    }

    /// Two seconds of real load on this PC's card (unelevated, writes nothing).
    #[test]
    #[ignore = "loads the GPU; run with --ignored"]
    fn a_short_run_on_this_card_is_stable() {
        let mut ticks = vec![];
        match run(2, |t| {
            ticks.push(t.elapsed_s);
            true
        }) {
            Ok(end) => {
                assert!(end.stable && !end.stopped && end.errors == 0, "{end:?}");
                assert_eq!(ticks.first(), Some(&1), "{ticks:?}");
            }
            Err(e) => println!("no CUDA on this PC: {e}"),
        }
    }
}
