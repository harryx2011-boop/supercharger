use super::*;
use supercharge_core::tools::{Area, Level};

fn argv(s: &str) -> Vec<String> {
    s.split(' ').map(String::from).collect()
}

#[test]
fn levels_set_takes_fixed_names_only() {
    assert_eq!(levels_request(&argv("--area memory --level clean --out o")), Ok(Request::LevelsSet { area: Area::Memory, level: Level::Clean }));
    assert!(levels_request(&argv("--area Memory --level clean")).is_err());
    assert!(levels_request(&argv("--area memory --level expert")).is_err());
    assert!(levels_request(&argv("--level tune")).is_err());
}

#[test]
fn approve_needs_one_answer_and_a_hex_id() {
    let id = "0123456789abcdef0123456789abcdef";
    assert_eq!(approve_request(&argv(&format!("--id {id} --allow --out o"))), Ok(Request::ApprovalAnswer { id: id.into(), allow: true }));
    assert_eq!(approve_request(&argv(&format!("--id {id} --deny"))), Ok(Request::ApprovalAnswer { id: id.into(), allow: false }));
    assert!(approve_request(&argv(&format!("--id {id} --allow --deny"))).is_err());
    assert!(approve_request(&argv(&format!("--id {id}"))).is_err());
    assert!(approve_request(&argv("--id x;calc --allow")).is_err());
}

#[test]
fn outcomes_are_plain_words() {
    assert_eq!(outcome(Ok(Response::Answered)), serde_json::json!({ "ok": true }));
    let v = outcome(Ok(Response::err(ErrorCode::NeedsElevation)));
    assert!(v["ok"] == false && v["message"].as_str().unwrap().contains("administrator"));
    let v = outcome(Ok(Response::err_detail(ErrorCode::BadRequest, "that request has expired")));
    assert_eq!(v["message"], "that request has expired");
    assert_eq!(outcome(Err("the Supercharge service is not running".into()))["ok"], false);
}
