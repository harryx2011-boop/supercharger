//! Per-point V/F offsets (spec F7): read the control table, change only the requested anchors,
//! SetControl, read it back. On any difference the deltas just written go back to zero and the
//! reply is `readback_mismatch`.
//!
//! Layout (MIT credits in nvapi.rs): the delta of curve anchor i is a signed i32 at
//! 0x58 + i * 36. simple-nvidia-undervolt writes it as `CtrlEntryBase 0x64 + (i - 1) * 36 +
//! CtrlDeltaOffset 0x18`; green-curve as `0x44 + i * 0x24 + 0x14`; both give the same bytes. Anchor 0
//! has no control entry (NvApi.cs: "anchor 0 ... cannot be moved"), so it is never written.
//! Turing and later use plain kHz; Pascal uses half-kHz, where an unscaled write lands at half
//! depth (NvApi.cs CurveDeltaUnitScale calls that "the safe miss").
// ponytail: no Pascal scale detection; Harry's card is Turing. Add ClkDomainsGetInfo if a Pascal user appears.

use std::collections::BTreeMap;

use supercharge_core::protocol::{ErrorCode, Response};

use super::nvapi::{self, CONTROL_SIZE};

const DELTA_BASE: usize = 0x58;
const STRIDE: usize = 36;
const STEP_KHZ: i32 = 15_000;
const MAX_KHZ: i32 = 1_000_000;
/// Every anchor the control table can address, as NvApi.cs MaxCurveAnchors (255).
const MAX_ANCHORS: usize = (CONTROL_SIZE - DELTA_BASE - 4) / STRIDE + 1;

/// Byte position of anchor i's delta; None for anchor 0 and past the table.
fn pos(i: usize) -> Option<usize> {
    let p = DELTA_BASE + i * STRIDE;
    (i > 0 && p + 4 <= CONTROL_SIZE).then_some(p)
}

/// Nearest 15 MHz step, within ±1000 MHz (the most whole steps that fit: ±990 MHz).
pub fn snap(delta_khz: i32) -> i32 {
    let steps = MAX_KHZ / STEP_KHZ;
    ((f64::from(delta_khz) / f64::from(STEP_KHZ)).round() as i32).clamp(-steps, steps) * STEP_KHZ
}

/// `(anchor index, snapped delta)` for each requested voltage; a repeated voltage keeps its last
/// delta, anchor 0 is skipped. None when a voltage is not on this card's curve.
pub fn targets(anchors_uv: &[u32], deltas: &[(u32, i32)]) -> Option<Vec<(usize, i32)>> {
    let mut out = BTreeMap::new();
    for &(uv, d) in deltas {
        let i = anchors_uv.iter().position(|&a| a == uv)?;
        if pos(i).is_some() {
            out.insert(i, snap(d));
        }
    }
    Some(out.into_iter().collect())
}

pub fn delta(control: &[u8], i: usize) -> Option<i32> {
    let p = pos(i)?;
    control.get(p..p + 4).and_then(|s| s.try_into().ok()).map(i32::from_le_bytes)
}

pub fn write(control: &mut [u8], targets: &[(usize, i32)]) {
    for &(i, d) in targets {
        if let Some(p) = pos(i) {
            control[p..p + 4].copy_from_slice(&d.to_le_bytes());
        }
    }
}

/// True when the read-back table does not hold every target.
pub fn mismatched(control: &[u8], targets: &[(usize, i32)]) -> bool {
    targets.iter().any(|&(i, d)| delta(control, i) != Some(d))
}

/// Anchors 1..count with a non-zero delta.
pub fn nonzero(control: &[u8], count: usize) -> u32 {
    (1..count).filter(|&i| delta(control, i).is_some_and(|d| d != 0)).count() as u32
}

fn error(code: ErrorCode) -> Response {
    Response::err(code)
}

pub fn set(deltas: Vec<(u32, i32)>) -> Response {
    let (Some(nv), Some(n)) = (nvapi::get(), super::writable()) else { return error(ErrorCode::NoGpu) };
    let read = nv.mask().and_then(|m| Ok((nv.anchors(&m)?, nv.control(&m)?, m)));
    let Ok((anchors, mut control, mask)) = read else { return error(ErrorCode::NoGpu) };
    let Some(want) = targets(&anchors, &deltas) else { return error(ErrorCode::BadRequest) };
    if want.is_empty() {
        return Response::Applied { gpu: super::state(n) };
    }
    write(control.bytes_mut(), &want);
    let wrote = nv.set_control(&mut control, &mask);
    let back = nv.control(&mask);
    if wrote.is_err() || back.as_ref().map_or(true, |b| mismatched(b.bytes(), &want)) {
        let detail = match (&wrote, &back) {
            (Err(e), _) => format!("the driver refused the curve write: {e}"),
            (Ok(()), Err(e)) => format!("the curve could not be read back: {e}"),
            (Ok(()), Ok(_)) => format!("the card did not keep {} of the {} points; they were zeroed", want.len(), want.len()),
        };
        eprintln!("set_vf_curve: {detail}");
        let zero: Vec<_> = want.iter().map(|&(i, _)| (i, 0)).collect();
        if let Ok(mut c) = nv.control(&mask) {
            write(c.bytes_mut(), &zero);
            let _ = nv.set_control(&mut c, &mask);
        }
        return Response::err_detail(ErrorCode::ReadbackMismatch, detail);
    }
    Response::Applied { gpu: super::state(n) }
}

/// Zeroes every delta the table can address (as NvApi.cs does on reset, so a delta past a
/// truncated status read also clears), then checks the read-back.
pub fn reset_all() -> Result<(), String> {
    let nv = nvapi::get().ok_or("no NVAPI")?;
    let mask = nv.mask()?;
    let mut control = nv.control(&mask)?;
    if nonzero(control.bytes(), MAX_ANCHORS) == 0 {
        return Ok(());
    }
    let zero: Vec<_> = (1..MAX_ANCHORS).map(|i| (i, 0)).collect();
    write(control.bytes_mut(), &zero);
    nv.set_control(&mut control, &mask)?;
    match nonzero(nv.control(&mask)?.bytes(), MAX_ANCHORS) {
        0 => Ok(()),
        left => Err(format!("{left} deltas still set after reset")),
    }
}

/// How many curve anchors carry a delta now.
pub fn count() -> Option<u32> {
    let nv = nvapi::get()?;
    let mask = nv.mask().ok()?;
    let anchors = nv.anchors(&mask).ok()?;
    Some(nonzero(nv.control(&mask).ok()?.bytes(), anchors.len()))
}

#[cfg(test)]
mod tests {
    use super::*;

    const UV: [u32; 4] = [700_000, 712_500, 725_000, 737_500];

    #[test]
    fn f7_deltas_snap_to_15_mhz_within_1000() {
        assert_eq!(snap(14_000), 15_000);
        assert_eq!(snap(-22_000), -15_000);
        assert_eq!(snap(-23_000), -30_000);
        assert_eq!(snap(0), 0);
        assert_eq!(snap(2_000_000), 990_000);
        assert_eq!(snap(i32::MIN), -990_000);
        assert_eq!(MAX_ANCHORS, 255);
    }

    #[test]
    fn f7_targets_map_voltages_to_anchors_and_skip_anchor_0() {
        let t = targets(&UV, &[(725_000, 14_000), (700_000, 30_000), (712_500, -1), (725_000, 46_000)]).unwrap();
        assert_eq!(t, [(1, 0), (2, 45_000)]);
        assert_eq!(targets(&UV, &[(999_999, 15_000)]), None, "a voltage not on the curve");
    }

    #[test]
    fn f7_read_back_compare_catches_any_difference() {
        let mut control = vec![0u8; CONTROL_SIZE];
        let want = [(1, 15_000), (3, -30_000)];
        write(&mut control, &want);
        assert_eq!(delta(&control, 3), Some(-30_000));
        assert_eq!(&control[DELTA_BASE + 36..DELTA_BASE + 40], &15_000i32.to_le_bytes(), "anchor 1 at 0x58 + 36");
        assert!(!mismatched(&control, &want));
        assert_eq!(nonzero(&control, UV.len()), 2);
        let mut driver_moved_it = control.clone();
        write(&mut driver_moved_it, &[(3, -15_000)]);
        assert!(mismatched(&driver_moved_it, &want));
        write(&mut control, &[(0, 99), (MAX_ANCHORS, 99)]);
        assert_eq!(&control[DELTA_BASE..DELTA_BASE + 4], &[0; 4], "anchor 0 is never written");
    }

    #[test]
    fn the_live_curve_reads_when_a_gpu_is_present() {
        match count() {
            Some(n) => println!("{n} curve points carry a delta"),
            None => println!("no NVAPI curve here"),
        }
    }
}
