use super::*;

#[test]
fn tcp_and_udp_events_carry_pid_and_size_first() {
    let mut data = 4242u32.to_le_bytes().to_vec();
    data.extend(1500u32.to_le_bytes());
    data.extend([0u8; 16]); // addresses and ports follow; not read
    assert_eq!(parse(10, &data), Some((4242, Dir::Tx, 1500)), "TCP v4 send");
    assert_eq!(parse(11, &data), Some((4242, Dir::Rx, 1500)), "TCP v4 receive");
    assert_eq!(parse(27, &data), Some((4242, Dir::Rx, 1500)), "TCP v6 receive");
    assert_eq!(parse(42, &data), Some((4242, Dir::Tx, 1500)), "UDP v4 send");
    assert_eq!(parse(59, &data), Some((4242, Dir::Rx, 1500)), "UDP v6 receive");
    assert_eq!(parse(12, &data), None, "connect and other events are not traffic");
    assert_eq!(parse(10, &data[..7]), None, "a short payload is ignored");
}

#[test]
fn rates_average_the_last_two_whole_seconds() {
    let mut m = Meter::default();
    m.add(100, 7, Dir::Rx, 1_000);
    m.add(101, 7, Dir::Rx, 3_000);
    m.add(101, 7, Dir::Tx, 500);
    m.add(102, 7, Dir::Rx, 99_999); // the current second is still filling: not counted yet
    m.add(99, 8, Dir::Tx, 4_000); // older than the window
    assert_eq!(m.rows(102), [NetRow { pid: 7, rx_bps: 2_000, tx_bps: 250 }]);
    assert_eq!(m.rows(103), [NetRow { pid: 7, rx_bps: 51_499, tx_bps: 250 }]);
    assert!(m.rows(200).is_empty(), "quiet processes drop out");
}

#[test]
fn rows_are_capped_busiest_first() {
    let mut m = Meter::default();
    for pid in 1..=(MAX_ROWS as u32 + 50) {
        m.add(10, pid, Dir::Tx, pid as u64 * 2);
    }
    let rows = m.rows(11);
    assert_eq!(rows.len(), MAX_ROWS);
    assert_eq!(rows[0].pid, MAX_ROWS as u32 + 50);
    assert!(rows.windows(2).all(|w| w[0].rx_bps + w[0].tx_bps >= w[1].rx_bps + w[1].tx_bps));
}

#[test]
fn old_buckets_are_dropped_so_memory_stays_bounded() {
    let mut m = Meter::default();
    for s in 0..1_000 {
        m.add(s, 1, Dir::Rx, 1);
    }
    assert!(m.buckets.len() <= 3, "{} buckets", m.buckets.len());
}

#[test]
fn the_session_stops_after_a_minute_without_a_caller() {
    assert!(!idle(100, 100) && !idle(100, 100 + IDLE_S));
    assert!(idle(100, 101 + IDLE_S));
}
