//! GPU 0: readings for the sampler, and the write verbs (plan Q61/Q62). The pipe only lets a
//! High-integrity client reach the writes (R12, `verbs::gate`). Every value is clamped here to
//! the range the card reports, every write is read back, and a failed write is undone.

pub mod curve;
pub mod fan;
pub mod nvapi;
pub mod nvml;

use supercharge_core::protocol::{ErrorCode, GpuState, Response};

use nvml::{Nvml, CLOCK_GRAPHICS, CLOCK_MEM};

/// What the card allows: power in mW, offsets in MHz, each `(min, max)`.
#[derive(Debug, Clone, Copy)]
pub struct Ranges {
    pub power_mw: (u32, u32),
    pub core_mhz: (i32, i32),
    pub mem_mhz: (i32, i32),
}

/// The values a `SetGpu` will write; `None` leaves a setting alone.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Plan {
    pub power_mw: Option<u32>,
    pub core_mhz: Option<i32>,
    pub mem_mhz: Option<i32>,
}

/// `max` then `min`, so a driver reporting min > max yields a value, not a panic.
fn fit<T: Ord>(v: T, (lo, hi): (T, T)) -> T {
    v.max(lo).min(hi)
}

/// F5: clamps a request to the card's ranges.
pub fn plan(power_w: Option<u32>, core_mhz: Option<i32>, mem_mhz: Option<i32>, r: &Ranges) -> Plan {
    Plan {
        power_mw: power_w.map(|w| fit(w.saturating_mul(1000), r.power_mw)),
        core_mhz: core_mhz.map(|v| fit(v, r.core_mhz)),
        mem_mhz: mem_mhz.map(|v| fit(v, r.mem_mhz)),
    }
}

/// Whether the read-back state shows every planned value.
pub fn holds(state: &GpuState, plan: &Plan) -> bool {
    plan.power_mw.is_none_or(|mw| state.power_limit_w == mw / 1000)
        && plan.core_mhz.is_none_or(|v| state.core_offset_mhz == v)
        && plan.mem_mhz.is_none_or(|v| state.mem_offset_mhz == v)
}

fn error(code: ErrorCode) -> Response {
    Response::err(code)
}

/// What went wrong with a SetGpu, in plain words, for the reply's `detail`.
pub fn mismatch_detail(plan: &Plan, after: &GpuState, wrote: &Result<(), String>) -> String {
    if let Err(e) = wrote {
        return format!("the driver refused the write: {e}");
    }
    let mut parts = Vec::new();
    if let Some(mw) = plan.power_mw.filter(|mw| after.power_limit_w != mw / 1000) {
        parts.push(format!("power limit: wrote {} W, card reads {} W", mw / 1000, after.power_limit_w));
    }
    if let Some(v) = plan.core_mhz.filter(|v| after.core_offset_mhz != *v) {
        parts.push(format!("core offset: wrote {v} MHz, card reads {} MHz", after.core_offset_mhz));
    }
    if let Some(v) = plan.mem_mhz.filter(|v| after.mem_offset_mhz != *v) {
        parts.push(format!("memory offset: wrote {v} MHz, card reads {} MHz", after.mem_offset_mhz));
    }
    parts.join("; ")
}

/// NVML index 0 and NVAPI's first handle are only surely the same card when there is one card.
// ponytail: refuses multi-GPU PCs outright; match the two by PCI bus id if one ever needs writes.
pub fn one_gpu(nvml_count: u32, nvapi_count: Option<u32>) -> bool {
    nvml_count == 1 && nvapi_count.is_none_or(|c| c == 1)
}

/// NVML for a write verb, or None (reply `no_gpu`) without exactly one NVIDIA GPU.
pub fn writable() -> Option<&'static Nvml> {
    nvml::get().filter(|n| one_gpu(n.count, nvapi::get().map(|a| a.count)))
}

/// A reset holds when every stock value read back, including a known stock power limit.
pub fn reset_held(after: &GpuState, stock: &Plan, wrote: bool, curve: bool) -> bool {
    stock.power_mw.is_some() && wrote && curve && holds(after, stock) && after.curve_deltas == 0 && after.fan_auto
}

/// A SetGpu's verdict: the card's read-back state when the write went through and every planned value
/// shows, else what went wrong. A read-back that failed is a mismatch, never a 0.
pub fn verify_set(p: &Plan, wrote: &Result<(), String>, after: &Result<GpuState, String>) -> Result<GpuState, String> {
    let after = after.as_ref().map_err(|e| e.clone())?;
    if wrote.is_err() || !holds(after, p) {
        return Err(mismatch_detail(p, after, wrote));
    }
    Ok(after.clone())
}

/// Whether a reset held, given a read-back that may have failed.
pub fn reset_verdict(after: &Result<GpuState, String>, stock: &Plan, wrote: bool, curve: bool) -> bool {
    after.as_ref().is_ok_and(|a| reset_held(a, stock, wrote, curve))
}

/// The card as it is now, read back (never echoed from a request). An offset the driver will not
/// give is an error: the display `state` shows it as 0, but a write must not be proven by that.
pub fn read_back(n: &Nvml) -> Result<GpuState, String> {
    let offset = |t, what: &str| n.clock_offset(t).map(|o| o.offset_mhz).ok_or_else(|| format!("the {what} offset could not be read back"));
    Ok(GpuState { core_offset_mhz: offset(CLOCK_GRAPHICS, "core")?, mem_offset_mhz: offset(CLOCK_MEM, "memory")?, ..state(n) })
}

/// The card as it is now, read back (never echoed from a request).
pub fn state(n: &Nvml) -> GpuState {
    let offset = |t| n.clock_offset(t).map_or(0, |o| o.offset_mhz);
    GpuState {
        power_limit_w: n.power_limit_mw().unwrap_or(0) / 1000,
        core_offset_mhz: offset(CLOCK_GRAPHICS),
        mem_offset_mhz: offset(CLOCK_MEM),
        fan_auto: !fan::active() && !(0..n.fan_count()).any(|f| n.fan_manual(f) == Some(true)),
        curve_deltas: curve::count().unwrap_or(0),
    }
}

fn ranges(n: &Nvml) -> Option<Ranges> {
    let range = |t| n.clock_offset(t).map(|o| (o.min_mhz, o.max_mhz));
    Some(Ranges { power_mw: n.power_range_mw()?, core_mhz: range(CLOCK_GRAPHICS)?, mem_mhz: range(CLOCK_MEM)? })
}

fn write(n: &Nvml, p: &Plan) -> Result<(), String> {
    if let Some(mw) = p.power_mw {
        n.set_power_limit_mw(mw)?;
    }
    if let Some(v) = p.core_mhz {
        n.set_clock_offset(CLOCK_GRAPHICS, v)?;
    }
    if let Some(v) = p.mem_mhz {
        n.set_clock_offset(CLOCK_MEM, v)?;
    }
    Ok(())
}

pub fn set_gpu(power_w: Option<u32>, core_mhz: Option<i32>, mem_mhz: Option<i32>) -> Response {
    let Some(n) = writable() else { return error(ErrorCode::NoGpu) };
    let Some(r) = ranges(n) else { return error(ErrorCode::NoGpu) };
    let p = plan(power_w, core_mhz, mem_mhz, &r);
    // What to put back if the write fails: the same fields, at their current values.
    let before = Plan {
        power_mw: p.power_mw.and(n.power_limit_mw()),
        core_mhz: p.core_mhz.and(n.clock_offset(CLOCK_GRAPHICS).map(|o| o.offset_mhz)),
        mem_mhz: p.mem_mhz.and(n.clock_offset(CLOCK_MEM).map(|o| o.offset_mhz)),
    };
    let result = write(n, &p);
    match verify_set(&p, &result, &read_back(n)) {
        Ok(after) => Response::Applied { gpu: after },
        Err(detail) => {
            eprintln!("set_gpu {p:?}: {detail}; restoring {before:?}");
            let _ = write(n, &before);
            Response::err_detail(ErrorCode::ReadbackMismatch, detail)
        }
    }
}

/// Stock power limit, zero offsets, the driver's fan curve, zero V/F deltas.
pub fn reset() -> Response {
    let Some(n) = writable() else { return error(ErrorCode::NoGpu) };
    fan::release(n);
    let stock = Plan { power_mw: n.power_default_mw(), core_mhz: Some(0), mem_mhz: Some(0) };
    let wrote = write(n, &stock);
    let curve = curve::reset_all();
    let after = read_back(n);
    if !reset_verdict(&after, &stock, wrote.is_ok(), curve.is_ok()) {
        let detail = format!("reset: power/offsets {wrote:?}, curve {curve:?}, card reads {after:?}");
        eprintln!("{detail}");
        return Response::err_detail(ErrorCode::ReadbackMismatch, detail);
    }
    Response::Applied { gpu: after.unwrap_or_else(|_| state(n)) }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Harry's RTX 2070 SUPER (ADR 0001).
    const RTX_2070_SUPER: Ranges = Ranges { power_mw: (125_000, 240_000), core_mhz: (-1000, 1000), mem_mhz: (-2000, 6000) };

    #[test]
    fn f5_requests_clamp_to_the_cards_ranges() {
        let p = plan(Some(999), Some(5000), None, &RTX_2070_SUPER);
        assert_eq!(p, Plan { power_mw: Some(240_000), core_mhz: Some(1000), mem_mhz: None });
        let p = plan(Some(0), Some(-5000), Some(-9000), &RTX_2070_SUPER);
        assert_eq!(p, Plan { power_mw: Some(125_000), core_mhz: Some(-1000), mem_mhz: Some(-2000) });
        let p = plan(Some(u32::MAX), Some(i32::MAX), Some(7000), &RTX_2070_SUPER);
        assert_eq!(p, Plan { power_mw: Some(240_000), core_mhz: Some(1000), mem_mhz: Some(6000) });
        assert_eq!(plan(Some(200), Some(105), Some(500), &RTX_2070_SUPER), Plan { power_mw: Some(200_000), core_mhz: Some(105), mem_mhz: Some(500) });
    }

    #[test]
    fn a_driver_range_upside_down_still_gives_a_value() {
        let odd = Ranges { power_mw: (240_000, 125_000), ..RTX_2070_SUPER };
        assert_eq!(plan(Some(200), None, None, &odd).power_mw, Some(125_000));
    }

    #[test]
    fn a_mismatch_says_what_was_written_and_what_the_card_reads() {
        let after = GpuState { power_limit_w: 215, core_offset_mhz: 0, mem_offset_mhz: 0, fan_auto: true, curve_deltas: 0 };
        let p = Plan { power_mw: Some(200_000), core_mhz: Some(0), mem_mhz: None };
        assert_eq!(mismatch_detail(&p, &after, &Ok(())), "power limit: wrote 200 W, card reads 215 W");
        let refused = Err("Insufficient Permissions (4)".to_string());
        assert_eq!(mismatch_detail(&p, &after, &refused), "the driver refused the write: Insufficient Permissions (4)");
    }

    #[test]
    fn writes_need_exactly_one_gpu_in_both_apis() {
        assert!(one_gpu(1, Some(1)) && one_gpu(1, None));
        assert!(!one_gpu(2, Some(2)) && !one_gpu(1, Some(2)) && !one_gpu(0, None));
    }

    #[test]
    fn a_reset_without_a_stock_power_limit_is_a_mismatch() {
        let s = GpuState { power_limit_w: 215, core_offset_mhz: 0, mem_offset_mhz: 0, fan_auto: true, curve_deltas: 0 };
        let stock = Plan { power_mw: Some(215_000), core_mhz: Some(0), mem_mhz: Some(0) };
        assert!(reset_held(&s, &stock, true, true));
        assert!(!reset_held(&s, &Plan { power_mw: None, ..stock }, true, true), "stock limit unknown");
        assert!(!reset_held(&GpuState { fan_auto: false, ..s.clone() }, &stock, true, true));
        assert!(!reset_held(&s, &stock, true, false), "curve reset failed");
    }

    #[test]
    fn read_back_must_show_every_planned_value() {
        let s = GpuState { power_limit_w: 240, core_offset_mhz: 1000, mem_offset_mhz: 0, fan_auto: true, curve_deltas: 0 };
        assert!(holds(&s, &Plan { power_mw: Some(240_000), core_mhz: Some(1000), mem_mhz: None }));
        assert!(!holds(&s, &Plan { power_mw: None, core_mhz: None, mem_mhz: Some(500) }));
        assert!(!holds(&s, &Plan { power_mw: Some(200_000), core_mhz: None, mem_mhz: None }));
    }

    #[test]
    fn an_offset_the_card_would_not_read_back_is_a_mismatch_even_when_zero_was_asked() {
        let ok = GpuState { power_limit_w: 215, core_offset_mhz: 0, mem_offset_mhz: 0, fan_auto: true, curve_deltas: 0 };
        let zero = Plan { power_mw: None, core_mhz: Some(0), mem_mhz: None };
        assert_eq!(verify_set(&zero, &Ok(()), &Ok(ok.clone())), Ok(ok.clone()), "a read 0 is proof");
        let err = verify_set(&zero, &Ok(()), &Err("the core offset could not be read back".into())).unwrap_err();
        assert!(err.contains("could not be read back"), "{err}");
        let stock = Plan { power_mw: Some(215_000), core_mhz: Some(0), mem_mhz: Some(0) };
        assert!(reset_verdict(&Ok(ok), &stock, true, true) && !reset_verdict(&Err("x".into()), &stock, true, true));
    }
}
