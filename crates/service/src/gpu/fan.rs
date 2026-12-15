//! Fan curve run by the service (spec F6): every 2 s, fan speed from GPU temperature through
//! `nvmlDeviceSetFanSpeed_v2`. An empty curve, a service stop or any error hands every fan back to
//! the driver (`nvmlDeviceSetDefaultFanSpeed_v2`). Nothing persists across a restart.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use std::time::Duration;

use supercharge_core::protocol::{ErrorCode, FanPoint, Response};

use super::nvml::{self, Nvml};

const EVERY: Duration = Duration::from_secs(2);
/// Lowest manual speed when the driver does not report its range: never stop the fans.
const FLOOR_PCT: u32 = 30;

/// The active curve, sorted by temperature; empty = driver control.
static CURVE: Mutex<Vec<FanPoint>> = Mutex::new(Vec::new());

fn curve() -> std::sync::MutexGuard<'static, Vec<FanPoint>> {
    CURVE.lock().unwrap_or_else(|p| p.into_inner())
}

pub fn active() -> bool {
    !curve().is_empty()
}

/// Fan percent for `temp_c` on a curve sorted by temperature: the first speed below the first
/// point, the last above the last, linear between. None for an empty curve (driver control).
pub fn target(points: &[FanPoint], temp_c: u32) -> Option<u8> {
    let first = points.first()?;
    let last = points.last()?;
    if temp_c <= u32::from(first.temp_c) {
        return Some(first.speed_pct);
    }
    if temp_c >= u32::from(last.temp_c) {
        return Some(last.speed_pct);
    }
    let w = points.windows(2).find(|w| temp_c <= u32::from(w[1].temp_c))?;
    let (t0, t1) = (f64::from(w[0].temp_c), f64::from(w[1].temp_c));
    let (s0, s1) = (f64::from(w[0].speed_pct), f64::from(w[1].speed_pct));
    // t1 > t0 here: temp_c is above w[0] (or the window before would have matched) and at most w[1].
    Some((s0 + (s1 - s0) * (f64::from(temp_c) - t0) / (t1 - t0)).round() as u8)
}

/// Sets every fan to the curve's target for the current temperature.
fn apply(n: &Nvml, points: &[FanPoint]) -> Result<(), String> {
    let temp = n.temp_c().ok_or("no GPU temperature")?;
    let Some(pct) = target(points, temp) else { return Ok(()) };
    let pct = fit(pct, n.fan_range());
    for fan in 0..n.fan_count() {
        n.set_fan_pct(fan, pct)?;
    }
    Ok(())
}

/// A target within the driver's manual range; without a range, at least `FLOOR_PCT`.
pub fn fit(pct: u8, range: Option<(u32, u32)>) -> u32 {
    let (lo, hi) = range.unwrap_or((FLOOR_PCT, 100));
    u32::from(pct).max(lo).min(hi)
}

/// Fans left manual are stale at start (nothing persists by design: a crash or kill left them).
pub fn stale(manual: &[Option<bool>]) -> Vec<u32> {
    (0u32..).zip(manual).filter(|(_, m)| **m == Some(true)).map(|(f, _)| f).collect()
}

/// Clears the curve and gives every fan back to the driver.
pub fn release(n: &Nvml) {
    to_driver(n, &mut curve());
}

/// Called with the curve lock held, so the loop cannot re-apply a curve being released.
fn to_driver(n: &Nvml, curve: &mut Vec<FanPoint>) {
    curve.clear();
    for fan in 0..n.fan_count() {
        if let Err(e) = n.fan_to_driver(fan) {
            eprintln!("fan {fan} back to auto failed: {e}");
        }
    }
}

/// Called when the service or console stops.
pub fn release_if_active() {
    if let (true, Some(n)) = (active(), nvml::get()) {
        release(n);
    }
}

pub fn set_curve(mut points: Vec<FanPoint>) -> Response {
    let Some(n) = super::writable() else { return Response::err(ErrorCode::NoGpu) };
    if n.fan_count() == 0 {
        return Response::err(ErrorCode::NoGpu);
    }
    if points.iter().any(|p| p.speed_pct > 100) {
        return Response::err(ErrorCode::BadRequest);
    }
    points.sort_by_key(|p| p.temp_c);
    let mut active = curve();
    if points.is_empty() {
        to_driver(n, &mut active);
    } else {
        // Apply once now, so a driver that refuses manual fan control is reported, not looped.
        if let Err(e) = apply(n, &points) {
            eprintln!("fan curve refused: {e}");
            to_driver(n, &mut active);
            return Response::err_detail(ErrorCode::ReadbackMismatch, format!("the driver refused manual fan control: {e}"));
        }
        *active = points;
    }
    drop(active);
    Response::Applied { gpu: super::state(n) }
}

/// The 2 s loop. Idle while no curve is set. First hands back any fan a previous run left manual.
pub fn spawn(stop: &'static AtomicBool) {
    std::thread::spawn(move || {
        if let Some(n) = nvml::get() {
            let manual: Vec<_> = (0..n.fan_count()).map(|f| n.fan_manual(f)).collect();
            for fan in stale(&manual) {
                eprintln!("fan {fan} was left manual; back to auto: {:?}", n.fan_to_driver(fan));
            }
        }
        while !stop.load(Ordering::SeqCst) {
            std::thread::sleep(EVERY);
            let mut points = curve();
            let Some(n) = nvml::get().filter(|_| !points.is_empty()) else { continue };
            if let Err(e) = apply(n, &points) {
                eprintln!("fan curve stopped: {e}");
                to_driver(n, &mut points);
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pts(p: &[(u8, u8)]) -> Vec<FanPoint> {
        p.iter().map(|&(temp_c, speed_pct)| FanPoint { temp_c, speed_pct }).collect()
    }

    #[test]
    fn f6_fan_target_interpolates_between_points() {
        let c = pts(&[(40, 30), (80, 90)]);
        assert_eq!(target(&c, 60), Some(60));
        assert_eq!(target(&c, 70), Some(75));
        assert_eq!(target(&c, 20), Some(30), "below the first point: the first speed");
        assert_eq!(target(&c, 40), Some(30));
        assert_eq!(target(&c, 95), Some(90), "above the last point: the last speed");
        assert_eq!(target(&[], 60), None, "empty = auto");
    }

    #[test]
    fn f6_speed_stays_in_the_driver_range_and_never_reaches_0_without_one() {
        assert_eq!(fit(0, None), 30);
        assert_eq!(fit(80, None), 80);
        assert_eq!(fit(10, Some((25, 100))), 25);
        assert_eq!(fit(100, Some((0, 90))), 90);
    }

    #[test]
    fn only_fans_reported_manual_are_stale_at_start() {
        assert_eq!(stale(&[Some(false), Some(true), None, Some(true)]), [1, 3]);
        assert!(stale(&[]).is_empty());
    }

    #[test]
    fn f6_repeated_temperatures_and_three_points() {
        assert_eq!(target(&pts(&[(50, 20), (50, 80)]), 50), Some(20));
        assert_eq!(target(&pts(&[(50, 20), (50, 80)]), 51), Some(80));
        let c = pts(&[(30, 20), (60, 40), (90, 100)]);
        assert_eq!(target(&c, 45), Some(30));
        assert_eq!(target(&c, 75), Some(70));
    }
}
