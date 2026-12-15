//! Diagnose in the service (plan 2026-11-09-v0.3, goals 2-5). One thread samples every second
//! for the stutter recorder, checks heat every 5 s and private bytes every 5 minutes; nothing
//! touches the disk until a stutter is marked. Verbs: `StutterMark`, `BootDetail`, `HeatStatus`,
//! `Leaks`. Alerts go through `crate::alerts::push`, which keeps one per cause a day.

mod bootdetail;
mod heat;
mod leak;
mod probe;
mod procs;
mod ring;
mod stutter;
mod suspects;

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{LazyLock, Mutex};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use supercharge_core::alerts::{Alert, AlertKind};
use supercharge_core::diag::{Leak, StutterFile, StutterKind};
use supercharge_core::protocol::{ErrorCode, Request, Response};

use crate::sampler::now_s;

const HEAT_EVERY: u64 = 5;

#[derive(Default)]
struct State {
    recorder: stutter::Recorder,
    heat: heat::Heat,
    leaks: Vec<Leak>,
    /// Every process at the last tick, to name a marked pid.
    last: Vec<procs::Raw>,
    /// Set by `spawn` when this process may own `%ProgramData%\Supercharge` (the service, or an
    /// elevated console); tests and an unelevated console keep stutters in memory.
    persist: bool,
    dir: Option<PathBuf>,
}

static STATE: LazyLock<Mutex<State>> = LazyLock::new(Mutex::default);

fn state() -> std::sync::MutexGuard<'static, State> {
    STATE.lock().unwrap_or_else(|p| p.into_inner())
}

pub fn handle(request: Request) -> Response {
    match request {
        Request::StutterMark { kind, pid } => mark(kind, pid),
        Request::BootDetail => match bootdetail::read() {
            Ok(items) => Response::BootDetail { items },
            Err(e) => Response::err_detail(ErrorCode::BadRequest, e),
        },
        Request::HeatStatus => Response::Heat { heat: state().heat.state() },
        Request::Leaks => Response::Leaks { items: state().leaks.clone() },
        other => crate::verbs::not_built(&other),
    }
}

fn now_ms() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64)
}

fn mark(kind: StutterKind, pid: Option<u32>) -> Response {
    let mut s = state();
    let app = pid.and_then(|p| s.last.iter().find(|r| r.pid == p)).map_or("An app".to_string(), |r| r.name.trim_end_matches(".exe").to_string());
    if s.persist && s.dir.is_none() {
        s.dir = stutter::open_dir().map_err(|e| eprintln!("stutters in memory only: {e}")).ok();
    }
    let dir = s.dir.clone();
    match s.recorder.mark(kind, app, now_ms(), dir.as_deref()) {
        Ok(file) => {
            drop(s);
            crate::alerts::push(stutter_alert(&file, &local_hhmm(file.t)));
            Response::Marked { id: file.id }
        }
        Err(retry_after_s) => Response::Cooldown { retry_after_s },
    }
}

pub fn stutter_alert(file: &StutterFile, at: &str) -> Alert {
    let what = match file.kind {
        StutterKind::Hang => "stopped responding",
        StutterKind::Frame => "stuttered",
        StutterKind::Input => "lagged",
    };
    let body = match file.suspects.first() {
        Some(top) => format!("Most likely {}: {}.", top.name, top.evidence.first().map_or("", String::as_str)),
        None => "Nothing else was busy then. Open Diagnose to see the full record.".into(),
    };
    Alert {
        cause: "stutter".into(),
        t: file.t,
        kind: AlertKind::Stutter,
        title: format!("{} {what} at {at}", file.app),
        body,
        tab: "diagnose".into(),
        focus: Some(format!("stutter:{}", file.id)),
        critical: false,
        popup: true,
        action: None,
    }
}

/// "HH:MM" in local time (daylight saving included).
pub fn local_hhmm(t: u64) -> String {
    use windows_sys::Win32::Foundation::{FILETIME, SYSTEMTIME};
    use windows_sys::Win32::System::Time::{FileTimeToSystemTime, SystemTimeToTzSpecificLocalTime};
    let ft = (t + 11_644_473_600) * 10_000_000;
    let ft = FILETIME { dwLowDateTime: ft as u32, dwHighDateTime: (ft >> 32) as u32 };
    let (mut utc, mut local): (SYSTEMTIME, SYSTEMTIME) = unsafe { std::mem::zeroed() };
    let ok = unsafe { FileTimeToSystemTime(&ft, &mut utc) != 0 && SystemTimeToTzSpecificLocalTime(std::ptr::null(), &utc, &mut local) != 0 };
    if ok { format!("{:02}:{:02}", local.wHour, local.wMinute) } else { format!("{:02}:{:02}", t / 3_600 % 24, t / 60 % 60) }
}

/// Starts the recorder and detector thread; it stops when `stop` is set.
pub fn spawn(stop: &'static AtomicBool) {
    state().persist = crate::token::own().is_some_and(|t| t.integrity >= crate::install::HIGH_RID);
    std::thread::spawn(move || run(stop));
}

fn run(stop: &AtomicBool) {
    let (mut probe, mut procs, mut leaks) = (probe::Probe::open(), procs::Procs::default(), leak::LeakWatch::default());
    let mut next = Instant::now();
    for tick in 0u64.. {
        next += Duration::from_secs(1);
        while Instant::now() < next {
            if stop.load(Ordering::SeqCst) {
                return;
            }
            std::thread::sleep(Duration::from_millis(250).min(next.saturating_duration_since(Instant::now())));
        }
        let alerts = step(tick, now_s(), &mut probe, &mut procs, &mut leaks);
        for a in alerts {
            crate::alerts::push(a);
        }
    }
}

/// One second of recording; returns the alerts it raised.
fn step(tick: u64, t: u64, probe: &mut probe::Probe, procs: &mut procs::Procs, leaks: &mut leak::LeakWatch) -> Vec<Alert> {
    let sys = probe.read();
    let round = procs.read(&sys.gpu_procs);
    let sample = ring::Sample {
        t,
        cpu_pct: sys.cpu_pct,
        dpc_pct: sys.dpc_pct,
        hard_faults: round.hard_faults,
        gpu_clock_mhz: sys.gpu_clock_mhz,
        gpu_temp_c: sys.gpu_temp_c,
        gpu_slow: sys.heat.gpu_bits.and_then(|b| heat::gpu_reasons(b).first().copied()),
        procs: ring::keep_busiest(round.points),
    };
    let found = tick.is_multiple_of(leak::EVERY_S).then(|| {
        let rows: Vec<(u32, u64, &str, u64)> = round.raw.iter().map(|r| (r.pid, r.create, &*r.name, r.private_bytes)).collect();
        leaks.update(t, &rows)
    });
    let mut s = state();
    s.recorder.tick(sample);
    s.last = round.raw;
    let mut alerts = if tick.is_multiple_of(HEAT_EVERY) { s.heat.update(&sys.heat, HEAT_EVERY as u32, t) } else { vec![] };
    if let Some(found) = found {
        alerts.extend(found.iter().map(|l| leak::alert(l, &local_hhmm(l.since_t), t)));
        s.leaks = found;
    }
    alerts
}

#[cfg(test)]
#[path = "tests/verbs.rs"]
mod tests;
