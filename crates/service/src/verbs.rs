//! What each pipe verb does. A new verb is one arm here plus its protocol entry (R9 allowlist).

use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

use supercharge_core::memory::optimize_wait;
use supercharge_core::protocol::{needs_high_il, ErrorCode, Request, Response};

/// When Optimize last ran, for the per-caller cooldown (threat model R13).
static LAST_OPTIMIZE: Mutex<Option<u64>> = Mutex::new(None);

/// F4 / threat model R12: a GPU write, a level raise or a profile change from a client below High
/// integrity is refused before anything is read or written. The app reaches them through the
/// UAC-elevated CLI.
pub fn gate(request: &Request, elevated: bool) -> Option<Response> {
    (needs_high_il(request) && !elevated).then_some(Response::err(ErrorCode::NeedsElevation))
}

/// `elevated`: the client token is High integrity or above (read in pipe.rs).
pub fn handle(request: Request, elevated: bool) -> Response {
    if let Some(refused) = gate(&request, elevated) {
        return refused;
    }
    match request {
        Request::Ping => Response::Pong,
        Request::Optimize => optimize(),
        Request::History { range } => Response::History { buckets: crate::history::read(range, crate::sampler::now_s()) },
        Request::SetGpu { power_limit_w, core_offset_mhz, mem_offset_mhz } => crate::gpu::set_gpu(power_limit_w, core_offset_mhz, mem_offset_mhz),
        Request::SetFanCurve { points } => crate::gpu::fan::set_curve(points),
        Request::SetVfCurve { deltas } => crate::gpu::curve::set(deltas),
        Request::ResetGpu => crate::gpu::reset(),
        // Task Manager reads (plan 2026-11-07-lively Q78, Q87); both read-only, no client input.
        Request::NetByProcess => Response::NetByProcess { rows: crate::netetw::rows() },
        Request::BootTimes => match crate::boot::read() {
            Ok(boots) => Response::BootTimes { boots },
            Err(e) => Response::err_detail(ErrorCode::BadRequest, e),
        },
        // Plan 2026-11-09-v0.3: one module per group, so the owning agent edits only its module.
        r @ (Request::LevelsGet | Request::LevelsSet { .. }) => crate::levels::handle(r, elevated),
        r @ (Request::ApprovalAsk { .. } | Request::ApprovalsPending | Request::ApprovalAnswer { .. } | Request::ApprovalTake { .. }) => {
            crate::approvals::handle(r, elevated)
        }
        r @ (Request::StutterMark { .. } | Request::BootDetail | Request::HeatStatus | Request::Leaks) => crate::diag::handle(r),
        Request::AlertsTake => Response::Alerts { items: crate::alerts::take() },
        r @ (Request::ProfilesGet | Request::ProfilesSet { .. } | Request::ProfileUndo) => crate::profiles::handle(r, elevated),
    }
}

/// What a stub module answers until its agent builds it.
pub fn not_built(request: &Request) -> Response {
    Response::err_detail(ErrorCode::BadRequest, format!("{}: not built yet", supercharge_core::protocol::verb(request)))
}

fn now_ms() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64)
}

/// Optimize behind the 60 s cooldown every caller shares (R13): the pipe verb and a Surge profile.
pub(crate) fn optimize() -> Response {
    let mut last = LAST_OPTIMIZE.lock().unwrap_or_else(|p| p.into_inner());
    let now = now_ms();
    if let Some(retry_after_s) = optimize_wait(*last, now) {
        return Response::Cooldown { retry_after_s };
    }
    *last = Some(now);
    let report = crate::cleaners::optimize();
    eprintln!("optimize: {} -> {} MB available ({:+} MB)", report.avail_before_mb, report.avail_after_mb, report.freed_mb);
    Response::Optimized { report }
}

#[cfg(test)]
mod tests {
    use super::*;
    use supercharge_core::protocol::{is_gpu_write, FanPoint, HistoryRange};

    #[test]
    fn f2_history_answers_from_the_ring() {
        let Response::History { buckets } = handle(Request::History { range: HistoryRange::Week }, false) else { panic!("not history") };
        assert_eq!(buckets.len(), 168);
    }

    #[test]
    fn f4_writes_from_a_medium_integrity_client_need_elevation() {
        let writes = [
            Request::SetGpu { power_limit_w: Some(240), core_offset_mhz: Some(100), mem_offset_mhz: None },
            Request::SetFanCurve { points: vec![FanPoint { temp_c: 40, speed_pct: 30 }] },
            Request::SetVfCurve { deltas: vec![(800_000, 15_000)] },
            Request::ResetGpu,
        ];
        for w in writes {
            assert!(is_gpu_write(&w));
            // `handle` returns before any GPU call: this test never touches the card.
            assert_eq!(handle(w, false), Response::err(ErrorCode::NeedsElevation));
        }
        assert_eq!(gate(&Request::Ping, false), None);
        assert_eq!(gate(&Request::History { range: HistoryRange::Day }, false), None);
        assert_eq!(gate(&Request::ResetGpu, true), None, "High integrity passes the gate");
    }

    #[test]
    fn r13_the_shared_optimize_waits_out_the_cooldown_for_every_caller() {
        *LAST_OPTIMIZE.lock().unwrap_or_else(|p| p.into_inner()) = Some(now_ms());
        // Within the cooldown no cleaner runs, so this never trims or purges anything.
        assert!(matches!(optimize(), Response::Cooldown { .. }));
        assert!(matches!(handle(Request::Optimize, false), Response::Cooldown { .. }));
    }

    #[test]
    fn v03_level_and_profile_changes_need_elevation_and_reads_do_not() {
        use supercharge_core::tools::{Area, Level};
        for w in [Request::LevelsSet { area: Area::Memory, level: Level::Tune }, Request::ProfilesSet { enabled: true, profiles: vec![] }] {
            assert_eq!(handle(w, false), Response::err(ErrorCode::NeedsElevation));
        }
        for r in [Request::LevelsGet, Request::AlertsTake, Request::ProfilesGet, Request::ProfileUndo, Request::BootDetail] {
            assert_eq!(gate(&r, false), None);
        }
        assert!(matches!(handle(Request::AlertsTake, false), Response::Alerts { .. }));
    }
}
