use super::gateway::{self, Deps, Snapshot};
use super::store::Store;
use serde_json::{json, Value};

fn temp_store(tag: &str) -> Store {
    let dir = std::env::temp_dir().join(format!("supercharge-queue-test-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    Store { dir }
}

fn snap(cpu: f64) -> Option<Snapshot> {
    Some(Snapshot { names: vec!["explorer.exe".into()], cpu_pct: Some(cpu), gpu_pct: Some(5.0), ram_pct: 40.0, gpu: None })
}
fn busy() -> Option<Snapshot> {
    snap(70.0)
}
fn gaming() -> Option<Snapshot> {
    Some(Snapshot { names: vec!["RobloxPlayerBeta.exe".into()], ..snap(10.0).unwrap() })
}
fn off() -> bool {
    false
}
fn on() -> bool {
    true
}
fn alive(_: u64) -> bool {
    true
}
fn dead(_: u64) -> bool {
    false
}

fn deps(tag: &str, snapshot: fn() -> Option<Snapshot>, hold: fn() -> bool) -> Deps {
    Deps { store: temp_store(tag), snapshot, hold, alive }
}

fn ask(d: &Deps, label: &str) -> Value {
    gateway::ask(d, "build", label, 0.0, "test", None)
}

#[test]
fn a_node_written_queue_file_round_trips_with_its_fields() {
    let store = temp_store("format");
    std::fs::create_dir_all(&store.dir).unwrap();
    let node = json!({"updatedAt": "2026-11-09T01:05:01.761Z", "load": {"cpu": 51, "ram": 52, "gpu": 17}, "jobs": [
        {"id": "jmw8hvm6el5y", "kind": "test", "label": "Sentinel tests", "requestedBy": "wave2", "priority": 0, "state": "waiting",
         "queuedAt": "2099-01-01T00:00:00.000Z", "lastSeen": "2099-01-01T00:00:00.000Z", "pid": 4242, "extraField": "kept"}],
        "log": [{"at": "2026-11-09T01:05:01.761Z", "jobId": "jmw8hvm6el5y", "event": "queued"}]});
    std::fs::write(store.dir.join("queue.json"), serde_json::to_string_pretty(&node).unwrap()).unwrap();
    store.update(|q| q.touch("jmw8hvm6el5y", 0)).unwrap();
    let back: Value = serde_json::from_str(&std::fs::read_to_string(store.dir.join("queue.json")).unwrap()).unwrap();
    let job = &back["jobs"][0];
    assert_eq!((job["extraField"].as_str(), job["priority"].as_i64(), job["pid"].as_u64()), (Some("kept"), Some(0), Some(4242)));
    assert_eq!(job["lastSeen"], "1970-01-01T00:00:00.000Z");
    assert_eq!(back["log"].as_array().unwrap().len(), 1);
    assert!(!store.dir.join("queue.lock").exists(), "the lock is released");
}

#[test]
fn the_first_job_is_admitted_and_the_next_waits_until_it_is_done() {
    let d = deps("admit", busy, off);
    let first = ask(&d, "cortex build");
    assert_eq!(first["verdict"], "admit", "{first}");
    let second = ask(&d, "helix build");
    assert_eq!(second["verdict"], "wait", "70 % CPU plus a build does not fit: {second}");
    let id = second["id"].as_str().unwrap();
    assert_eq!(gateway::poll(&d, id)["verdict"], "wait");
    assert!(gateway::done(&d, first["id"].as_str().unwrap(), true).unwrap().is_some());
    assert_eq!(gateway::poll(&d, id)["verdict"], "admit");
    assert_eq!(gateway::poll(&d, "j-nope")["verdict"], "unknown");
}

#[test]
fn harrys_hold_and_a_running_game_make_jobs_wait() {
    let held = deps("hold", busy, on);
    assert_eq!(ask(&held, "a")["reason"], "Harry's hold is on");
    let game = deps("game", gaming, off);
    assert_eq!(ask(&game, "a")["reason"], "Roblox is running");
}

#[test]
fn bump_by_label_words_moves_a_job_to_the_front_and_hold_release_park_it() {
    let d = deps("bump", busy, on);
    let a = ask(&d, "composer typecheck")["id"].as_str().unwrap().to_string();
    let b = ask(&d, "cortex release build")["id"].as_str().unwrap().to_string();
    let bumped = gateway::bump(&d, None, Some("cortex build")).unwrap().unwrap();
    assert_eq!((bumped.id.as_str(), bumped.priority), (b.as_str(), 1.0));
    assert_eq!(d.store.read().waiting()[0].id, b);
    assert_eq!(gateway::hold_job(&d, &a).unwrap().unwrap().state, "held");
    assert!(gateway::hold_job(&d, &a).unwrap().is_none(), "only a waiting job can be held");
    assert_eq!(gateway::release_job(&d, &a).unwrap().unwrap().state, "waiting");
}

#[test]
fn a_waiting_job_of_a_dead_process_expires() {
    let d = deps("expire", busy, on);
    let id = gateway::ask(&d, "test", "t", 0.0, "x", Some(99_999))["id"].as_str().unwrap().to_string();
    let gone = Deps { alive: dead, ..d };
    assert_eq!(gateway::poll(&gone, &id)["verdict"], "failed");
}

#[test]
fn pc_check_rules_match_the_gate() {
    let names = vec!["Code.exe".to_string()];
    assert_eq!(gateway::decide(&names, Some(20.0), Some(10.0), true).0, "wait");
    assert_eq!(gateway::decide(&names, Some(20.0), Some(10.0), false).0, "run");
    assert_eq!(gateway::decide(&names, Some(90.0), Some(10.0), false).0, "wait", "busy without a game waits when Proton is not asked");
    assert_eq!(gateway::decide(&names, None, Some(10.0), false).0, "wait");
}

#[test]
fn queue_status_writes_priorities_as_javascript_numbers() {
    let d = deps("status", busy, on);
    ask(&d, "a");
    let s = super::summarize(&d.store.read(), true);
    assert_eq!(s["waiting"][0]["priority"], json!(0));
    assert!(s["waiting"][0]["priority"].is_i64());
}
