//! 24/7 history (plan Q64, spec F2/F3): the ring of 5 s samples, its on-disk records and the
//! bucketing the `History` verb returns. A sample has the same shape as a `Bucket`.

use std::collections::VecDeque;
use std::sync::Mutex;

use supercharge_core::protocol::{Bucket, HistoryRange};

pub const KEEP_S: u64 = 7 * 86_400;
/// One sample on disk: `t` as u64, then the eight values as f32, NaN for none. Little-endian.
pub const RECORD: usize = 8 + 8 * 4;

/// Every sample from the last 7 days, oldest first.
pub static RING: Mutex<VecDeque<Bucket>> = Mutex::new(VecDeque::new());

fn values(b: &Bucket) -> [Option<f32>; 8] {
    [b.ram_used_pct, b.cache_mb, b.cpu_pct, b.gpu_pct, b.gpu_temp_c, b.gpu_w, b.disk_mbps, b.net_mbps]
}

fn from_values(t: u64, v: [Option<f32>; 8]) -> Bucket {
    let [ram_used_pct, cache_mb, cpu_pct, gpu_pct, gpu_temp_c, gpu_w, disk_mbps, net_mbps] = v;
    Bucket { t, ram_used_pct, cache_mb, cpu_pct, gpu_pct, gpu_temp_c, gpu_w, disk_mbps, net_mbps }
}

pub fn encode(s: &Bucket) -> [u8; RECORD] {
    let mut out = [0u8; RECORD];
    out[..8].copy_from_slice(&s.t.to_le_bytes());
    for (i, v) in values(s).into_iter().enumerate() {
        out[8 + i * 4..12 + i * 4].copy_from_slice(&v.unwrap_or(f32::NAN).to_le_bytes());
    }
    out
}

/// Whole records only; a torn last record (power cut mid-write) is dropped.
pub fn decode(bytes: &[u8]) -> Vec<Bucket> {
    bytes
        .as_chunks::<RECORD>()
        .0
        .iter()
        .map(|r| {
            let t = u64::from_le_bytes(r[..8].try_into().unwrap_or_default());
            let v = std::array::from_fn(|i| {
                let f = f32::from_le_bytes(r[8 + i * 4..12 + i * 4].try_into().unwrap_or_default());
                f.is_finite().then_some(f)
            });
            from_values(t, v)
        })
        .collect()
}

/// F3: drops samples older than 7 days. The ring is in time order, so they are all at the front.
pub fn compact(ring: &mut VecDeque<Bucket>, now: u64) {
    let cutoff = now.saturating_sub(KEEP_S);
    while ring.front().is_some_and(|s| s.t < cutoff) {
        ring.pop_front();
    }
}

/// Day files are named `<unix day>.bin`. Returns the ones wholly older than 7 days.
/// Anything not named that way is left alone.
pub fn expired_files(names: &[String], now: u64) -> Vec<String> {
    let first_kept_day = now.saturating_sub(KEEP_S) / 86_400;
    names
        .iter()
        .filter(|n| day_of(n).is_some_and(|d| d < first_kept_day))
        .cloned()
        .collect()
}

pub fn day_of(name: &str) -> Option<u64> {
    let stem = name.strip_suffix(".bin")?;
    if stem.is_empty() || !stem.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    stem.parse().ok()
}

/// F2: Day = 288 five-minute buckets, Week = 168 hourly, aligned to the bucket size, the last one
/// holding `now`. Each value is the average of the samples in its bucket (one decimal), or None.
pub fn buckets(samples: &[Bucket], range: HistoryRange, now: u64) -> Vec<Bucket> {
    let (size, count) = match range {
        HistoryRange::Day => (300u64, 288u64),
        HistoryRange::Week => (3_600, 168),
    };
    let start = (now / size + 1).saturating_sub(count) * size;
    let mut sums = vec![([0f64; 8], [0u32; 8]); count as usize];
    for s in samples.iter().filter(|s| s.t >= start) {
        let Some((sum, n)) = sums.get_mut(((s.t - start) / size) as usize) else { continue };
        for (i, v) in values(s).into_iter().enumerate() {
            if let Some(v) = v {
                sum[i] += f64::from(v);
                n[i] += 1;
            }
        }
    }
    sums.into_iter()
        .enumerate()
        .map(|(b, (sum, n))| {
            let v = std::array::from_fn(|i| (n[i] > 0).then(|| ((sum[i] / f64::from(n[i])) * 10.0).round() as f32 / 10.0));
            from_values(start + b as u64 * size, v)
        })
        .collect()
}

/// What the `History` verb answers.
pub fn read(range: HistoryRange, now: u64) -> Vec<Bucket> {
    let ring = RING.lock().unwrap_or_else(|p| p.into_inner());
    // Only the tail can fall inside the range; Day needs the last 24 h, not 7 days.
    let from = now.saturating_sub(match range {
        HistoryRange::Day => 86_400,
        HistoryRange::Week => KEEP_S,
    });
    let skip = ring.partition_point(|s| s.t < from);
    buckets(&ring.range(skip..).cloned().collect::<Vec<_>>(), range, now)
}

#[cfg(test)]
mod tests {
    use super::*;
    use supercharge_core::protocol::{encode as to_json, Response, MAX_FRAME};

    const NOW: u64 = 1_762_500_123;

    fn sample(t: u64, ram: f32) -> Bucket {
        Bucket { t, ram_used_pct: Some(ram), cpu_pct: Some(10.0), ..Bucket::default() }
    }

    #[test]
    fn f2_day_has_288_five_minute_buckets_ending_now() {
        // Every 5 s across two days, ram = 60 in even hours and 40 in odd ones.
        let samples: Vec<_> = (0..2 * 17_280)
            .map(|i| NOW - 2 * 86_400 + i * 5)
            .map(|t| sample(t, if (t / 3600).is_multiple_of(2) { 60.0 } else { 40.0 }))
            .collect();
        let b = buckets(&samples, HistoryRange::Day, NOW);
        assert_eq!(b.len(), 288);
        assert!(b.windows(2).all(|w| w[1].t == w[0].t + 300));
        let last = b.last().unwrap();
        assert!(last.t <= NOW && NOW < last.t + 300, "the last bucket holds now");
        assert!(b[0].t.is_multiple_of(300));
        let full = &b[100];
        assert_eq!(full.ram_used_pct, Some(if (full.t / 3600).is_multiple_of(2) { 60.0 } else { 40.0 }));
        assert_eq!(full.cpu_pct, Some(10.0));
        assert_eq!(full.gpu_pct, None, "no gpu value in any sample");
    }

    #[test]
    fn f2_values_average_and_empty_buckets_are_none() {
        let start = (NOW / 300 + 1 - 288) * 300;
        let samples = [sample(start - 5, 99.0), sample(start + 10, 50.0), sample(start + 20, 61.0)];
        let b = buckets(&samples, HistoryRange::Day, NOW);
        assert_eq!(b[0].ram_used_pct, Some(55.5));
        assert!(b[1..].iter().all(|x| x.ram_used_pct.is_none() && x.cpu_pct.is_none()));
        let w = buckets(&[], HistoryRange::Week, NOW);
        assert_eq!(w.len(), 168);
        assert!(w.windows(2).all(|p| p[1].t == p[0].t + 3600));
        assert!(w.iter().all(|x| *x == Bucket { t: x.t, ..Bucket::default() }));
    }

    #[test]
    fn f3_compaction_drops_samples_older_than_7_days() {
        let mut ring: VecDeque<_> = [NOW - KEEP_S - 10, NOW - KEEP_S - 1, NOW - KEEP_S, NOW - 5].into_iter().map(|t| sample(t, 1.0)).collect();
        compact(&mut ring, NOW);
        assert_eq!(ring.iter().map(|s| s.t).collect::<Vec<_>>(), [NOW - KEEP_S, NOW - 5]);
        let today = NOW / 86_400;
        let names: Vec<String> = [today - 8, today - 7, today, 1]
            .iter()
            .map(|d| format!("{d}.bin"))
            .chain(["notes.txt".into(), ".bin".into(), "12a.bin".into()])
            .collect();
        // Day today-7 still holds samples newer than the cutoff, so it stays.
        assert_eq!(expired_files(&names, NOW), [format!("{}.bin", today - 8), "1.bin".into()]);
    }

    #[test]
    fn records_round_trip_and_a_torn_tail_is_dropped() {
        let s = Bucket { t: NOW, ram_used_pct: Some(61.5), cache_mb: Some(2048.0), gpu_w: None, net_mbps: Some(0.0), ..Bucket::default() };
        let mut bytes = encode(&s).to_vec();
        bytes.extend_from_slice(&[1, 2, 3]);
        assert_eq!(decode(&bytes), [s]);
    }

    #[test]
    fn both_ranges_fit_in_one_frame_when_every_value_is_set() {
        let full = |t| Bucket {
            t,
            ram_used_pct: Some(99.87654),
            cache_mb: Some(65_432.1),
            cpu_pct: Some(99.87654),
            gpu_pct: Some(99.87654),
            gpu_temp_c: Some(87.6543),
            gpu_w: Some(239.87654),
            disk_mbps: Some(6543.21),
            net_mbps: Some(1234.56),
        };
        for range in [HistoryRange::Day, HistoryRange::Week] {
            let samples: Vec<_> = (0..8 * 86_400 / 60).map(|i| full(NOW - 8 * 86_400 + i * 60)).collect();
            let body = to_json(&Response::History { buckets: buckets(&samples, range, NOW) });
            assert!(body.len() <= MAX_FRAME, "{range:?}: {} bytes", body.len());
        }
    }
}
