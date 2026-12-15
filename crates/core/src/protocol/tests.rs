use super::*;
use crate::alerts::{AlertAction, AlertKind};
use crate::diag::{BootDelayKind, ThrottleReason};
use crate::profiles::{ActiveProfile, DialLevel, RecorderSensitivity};

fn framed(body: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    write_frame(&mut out, body).unwrap();
    out
}

#[test]
fn protocol_verbs_are_allowlisted() {
    // Adding a verb fails this until the list and docs/threat-model/0001-service-pipe.md (R9) agree.
    let all = [Request::Ping, Request::Optimize];
    assert_eq!(all.iter().map(verb).collect::<Vec<_>>(), ["ping", "optimize"]);
    for r in all {
        assert_eq!(decode_request(&encode(&r)), Ok(r));
    }
}

#[test]
fn a_frame_round_trips() {
    let bytes = framed(br#"{"verb":"ping"}"#);
    assert_eq!(read_frame(&mut bytes.as_slice()).unwrap(), br#"{"verb":"ping"}"#);
}

#[test]
fn an_oversize_length_is_refused_before_reading_the_body() {
    let bytes = ((MAX_FRAME + 1) as u32).to_le_bytes();
    assert!(matches!(read_frame(&mut bytes.as_slice()), Err(FrameError::TooLarge(_))));
    assert!(write_frame(&mut Vec::new(), &vec![0; MAX_FRAME + 1]).is_err());
}

#[test]
fn a_truncated_frame_is_an_io_error() {
    let mut bytes = framed(br#"{"verb":"ping"}"#);
    bytes.truncate(8);
    assert!(matches!(read_frame(&mut bytes.as_slice()), Err(FrameError::Io(_))));
}

#[test]
fn unknown_verbs_extra_fields_and_junk_are_bad_requests() {
    for body in [
        &br#"{"verb":"run","cmd":"calc.exe"}"#[..],
        br#"{"verb":"ping","path":"C:\\x"}"#,
        br#"{"verb":1}"#,
        br#"{}"#,
        b"\xff\xfe not utf-8",
        b"",
    ] {
        assert_eq!(decode_request(body), Err(ErrorCode::BadRequest), "{body:?}");
    }
}

#[test]
fn random_bytes_never_panic() {
    let mut seed = 0x9E37_79B9_7F4A_7C15u64;
    for _ in 0..10_000 {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        let len = (seed % 64) as usize;
        let bytes: Vec<u8> = (0..len).map(|i| (seed >> (i % 8 * 8)) as u8).collect();
        let _ = read_frame(&mut bytes.as_slice());
        let _ = decode_request(&bytes);
    }
}

/// No `_` arm: a new verb stops this test compiling until it gets an example below (R9).
fn variant_index(r: &Request) -> usize {
    match r {
        Request::Ping => 0,
        Request::Optimize => 1,
        Request::History { .. } => 2,
        Request::SetGpu { .. } => 3,
        Request::SetFanCurve { .. } => 4,
        Request::SetVfCurve { .. } => 5,
        Request::ResetGpu => 6,
        Request::NetByProcess => 7,
        Request::BootTimes => 8,
        Request::LevelsGet => 9,
        Request::LevelsSet { .. } => 10,
        Request::ApprovalAsk { .. } => 11,
        Request::ApprovalsPending => 12,
        Request::ApprovalAnswer { .. } => 13,
        Request::ApprovalTake { .. } => 14,
        Request::StutterMark { .. } => 15,
        Request::BootDetail => 16,
        Request::HeatStatus => 17,
        Request::Leaks => 18,
        Request::AlertsTake => 19,
        Request::ProfilesGet => 20,
        Request::ProfilesSet { .. } => 21,
        Request::ProfileUndo => 22,
    }
}

#[test]
fn every_verb_has_an_example_and_a_write_flag() {
    let mut all = vec![Request::Ping, Request::Optimize, Request::NetByProcess, Request::BootTimes];
    all.extend(new_requests());
    all.extend(v03_requests());
    let mut seen: Vec<usize> = all.iter().map(variant_index).collect();
    seen.sort();
    seen.dedup();
    assert_eq!(seen, (0..23).collect::<Vec<_>>());
    let writes: Vec<_> = all.iter().filter(|r| is_gpu_write(r)).map(verb).collect();
    assert_eq!(writes, ["set_gpu", "set_fan_curve", "set_vf_curve", "reset_gpu"]);
    let high: Vec<_> = all.iter().filter(|r| needs_high_il(r)).map(verb).collect();
    assert_eq!(high, ["set_gpu", "set_fan_curve", "set_vf_curve", "reset_gpu", "levels_set", "profiles_set"]);
}

fn gaming() -> Profile {
    Profile {
        id: "gaming".into(),
        name: "Gaming".into(),
        level: DialLevel::Max,
        pause_cleaner: true,
        recorder: RecorderSensitivity::Sensitive,
        games: true,
        triggers: vec!["FortniteClient-Win64-Shipping.exe".into()],
    }
}

fn v03_requests() -> Vec<Request> {
    vec![
        Request::LevelsGet,
        Request::LevelsSet { area: Area::Memory, level: Level::Clean },
        Request::ApprovalAsk { tool: "cpu_lower".into(), args_json: r#"{"pid":4242}"#.into(), agent: AgentKind::ClaudeCode },
        Request::ApprovalsPending,
        Request::ApprovalAnswer { id: "a1b2".into(), allow: true },
        Request::ApprovalTake { id: "a1b2".into(), args_json: r#"{"pid":4242}"#.into() },
        Request::StutterMark { kind: StutterKind::Hang, pid: Some(4242) },
        Request::BootDetail,
        Request::HeatStatus,
        Request::Leaks,
        Request::AlertsTake,
        Request::ProfilesGet,
        Request::ProfilesSet { enabled: true, profiles: vec![gaming()] },
        Request::ProfileUndo,
    ]
}

#[test]
fn v03_verbs_round_trip_with_their_wire_names() {
    let names: Vec<_> = v03_requests().iter().map(verb).collect();
    assert_eq!(
        names,
        [
            "levels_get", "levels_set", "approval_ask", "approvals_pending", "approval_answer", "approval_take", "stutter_mark",
            "boot_detail", "heat_status", "leaks", "alerts_take", "profiles_get", "profiles_set", "profile_undo",
        ]
    );
    for r in v03_requests() {
        assert_eq!(decode_request(&encode(&r)), Ok(r));
    }
}

#[test]
fn v03_replies_round_trip() {
    let alert = Alert {
        cause: "overheat:gpu".into(),
        t: 1_762_600_000,
        kind: AlertKind::Overheat,
        title: "GPU is slowing itself down".into(),
        body: "84 C for 40 s".into(),
        tab: "diagnose".into(),
        focus: Some("heat".into()),
        critical: true,
        popup: true,
        action: Some(AlertAction::ProfileUndo),
    };
    let state = ProfilesState {
        enabled: true,
        profiles: vec![gaming()],
        active: Some(ActiveProfile { id: "gaming".into(), app: "Fortnite".into(), since_t: 1_762_600_000, previous: Some(DialLevel::Balanced) }),
    };
    let approval = Approval { id: "a1b2".into(), tool: "cpu_lower".into(), args_json: "{}".into(), agent: AgentKind::Codex, expert: false, expires_t: 9 };
    for r in [
        Response::Levels { levels: vec![AreaLevel { area: Area::Storage, level: Level::Watch }] },
        Response::ApprovalId { id: "a1b2".into() },
        Response::Approvals { items: vec![approval] },
        Response::Answered,
        Response::ApprovalState { status: ApprovalStatus::Used },
        Response::Marked { id: 1_762_600_000_123 },
        Response::BootDetail { items: vec![BootDelay { t: 1, event_id: 101, name: "OneDrive.exe".into(), kind: BootDelayKind::App, ms: 4_200 }] },
        Response::Heat {
            heat: HeatState { cpu_pct_of_max: Some(71.0), gpu_temp_c: Some(84.0), gpu_reasons: vec![ThrottleReason::Thermal], gpu_slow_s: 40, ..HeatState::default() },
        },
        Response::Leaks { items: vec![Leak { pid: 7, name: "Discord.exe".into(), private_bytes: 4 << 30, growth_bytes: 3 << 30, since_t: 1, mb_per_h: 400.0 }] },
        Response::Alerts { items: vec![alert] },
        Response::Profiles { state },
    ] {
        assert_eq!(decode_response(&encode(&r)), Some(r));
    }
}

#[test]
fn v03_oversized_or_unsafe_fields_are_bad_requests() {
    let long = "x".repeat(MAX_ID + 1);
    let mut bad_trigger = gaming();
    bad_trigger.triggers = vec![r"C:\Windows\System32\calc.exe".into()];
    let mut many_triggers = gaming();
    many_triggers.triggers = vec!["a.exe".into(); MAX_TRIGGERS + 1];
    for r in [
        Request::ApprovalAsk { tool: long.clone(), args_json: "{}".into(), agent: AgentKind::Other },
        Request::ApprovalAsk { tool: "cpu_lower".into(), args_json: "x".repeat(MAX_ARGS_JSON + 1), agent: AgentKind::Other },
        Request::ApprovalAnswer { id: long.clone(), allow: true },
        Request::ApprovalTake { id: long, args_json: "{}".into() },
        Request::ProfilesSet { enabled: true, profiles: vec![bad_trigger] },
        Request::ProfilesSet { enabled: true, profiles: vec![many_triggers] },
        Request::ProfilesSet { enabled: true, profiles: vec![gaming(); MAX_PROFILES + 1] },
    ] {
        assert_eq!(decode_request(&encode(&r)), Err(ErrorCode::BadRequest), "{}", verb(&r));
    }
    let extra = br#"{"verb":"levels_set","args":{"area":"memory","level":"tune","script":"x"}}"#;
    assert_eq!(decode_request(extra), Err(ErrorCode::BadRequest));
    let unknown_area = br#"{"verb":"levels_set","args":{"area":"kernel","level":"tune"}}"#;
    assert_eq!(decode_request(unknown_area), Err(ErrorCode::BadRequest));
}

fn new_requests() -> Vec<Request> {
    vec![
        Request::History { range: HistoryRange::Day },
        Request::History { range: HistoryRange::Week },
        Request::SetGpu { power_limit_w: Some(200), core_offset_mhz: Some(105), mem_offset_mhz: None },
        Request::SetFanCurve { points: vec![FanPoint { temp_c: 40, speed_pct: 30 }, FanPoint { temp_c: 80, speed_pct: 90 }] },
        Request::SetVfCurve { deltas: vec![(800_000, 15_000), (900_000, -30_000)] },
        Request::ResetGpu,
    ]
}

#[test]
fn f1_new_verbs_round_trip() {
    let names: Vec<_> = new_requests().iter().map(verb).collect();
    assert_eq!(names, ["history", "history", "set_gpu", "set_fan_curve", "set_vf_curve", "reset_gpu"]);
    for r in new_requests() {
        assert_eq!(decode_request(&encode(&r)), Ok(r));
    }
    let bucket = Bucket { t: 1_762_500_000, ram_used_pct: Some(61.5), cpu_pct: None, ..Bucket::default() };
    let gpu = GpuState { power_limit_w: 200, core_offset_mhz: 105, mem_offset_mhz: 0, fan_auto: true, curve_deltas: 3 };
    for r in [
        Response::History { buckets: vec![bucket] },
        Response::Applied { gpu },
        Response::err(ErrorCode::NeedsElevation),
        Response::err(ErrorCode::NoGpu),
        Response::err(ErrorCode::ReadbackMismatch),
    ] {
        assert_eq!(decode_response(&encode(&r)), Some(r));
    }
}

#[test]
fn f1_rejects_oversized_curve() {
    let big = Request::SetVfCurve { deltas: (0..=MAX_VF_POINTS as u32).map(|i| (i, 0)).collect() };
    assert_eq!(decode_request(&encode(&big)), Err(ErrorCode::BadRequest));
    let fans = Request::SetFanCurve { points: vec![FanPoint { temp_c: 50, speed_pct: 50 }; MAX_FAN_POINTS + 1] };
    assert_eq!(decode_request(&encode(&fans)), Err(ErrorCode::BadRequest));
    let extra = br#"{"verb":"set_gpu","args":{"power_limit_w":200,"script":"x"}}"#;
    assert_eq!(decode_request(extra), Err(ErrorCode::BadRequest));
}

#[test]
fn error_detail_round_trips_and_is_optional() {
    let r = Response::err_detail(ErrorCode::ReadbackMismatch, "power limit: wrote 200 W, card reads 215 W");
    assert_eq!(decode_response(&encode(&r)), Some(r));
    // An older service sends no detail; it still decodes, with none.
    assert_eq!(decode_response(br#"{"reply":"error","code":"no_gpu"}"#), Some(Response::err(ErrorCode::NoGpu)));
    assert_eq!(encode(&Response::err(ErrorCode::NoGpu)), br#"{"reply":"error","code":"no_gpu"}"#);
}

#[test]
fn read_verbs_for_task_manager_round_trip() {
    assert_eq!(verb(&Request::NetByProcess), "net_by_process");
    assert_eq!(verb(&Request::BootTimes), "boot_times");
    for r in [Request::NetByProcess, Request::BootTimes] {
        assert_eq!(decode_request(&encode(&r)), Ok(r));
    }
    for r in [
        Response::NetByProcess { rows: vec![NetRow { pid: 4242, rx_bps: 1_000, tx_bps: 20 }] },
        Response::BootTimes { boots: vec![Boot { t: 1_762_500_000, ms: 23_456 }] },
    ] {
        assert_eq!(decode_response(&encode(&r)), Some(r));
    }
}

#[test]
fn responses_round_trip() {
    for r in [Response::Pong, Response::err(ErrorCode::BadRequest)] {
        assert_eq!(decode_response(&encode(&r)), Some(r));
    }
}
