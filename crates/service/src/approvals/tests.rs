use super::*;
use supercharge_core::protocol::ErrorCode;

const T0: u64 = 1_000_000;
const ARGS: &str = r#"{"on":["dark-mode"]}"#;

fn asked(book: &mut Book, expert: bool) -> String {
    let Response::ApprovalId { id } = book.ask(new_id().unwrap(), "tweaks_apply", ARGS.into(), AgentKind::ClaudeCode, expert, T0) else { panic!("not asked") };
    id
}

#[test]
fn m5_an_approval_is_allowed_once_then_used() {
    let mut book = Book::default();
    let id = asked(&mut book, false);
    assert_eq!(book.take(&id, ARGS, T0 + 1), ApprovalStatus::Pending);
    assert_eq!(book.answer(&id, true, false, T0 + 2), Response::Answered);
    assert_eq!(book.take(&id, ARGS, T0 + 3), ApprovalStatus::Allowed);
    assert_eq!(book.take(&id, ARGS, T0 + 4), ApprovalStatus::Used, "a replay fails");
    assert_eq!(book.take("nope", ARGS, T0 + 4), ApprovalStatus::Unknown);
}

#[test]
fn m5_changed_args_are_denied() {
    let mut book = Book::default();
    let id = asked(&mut book, false);
    book.answer(&id, true, false, T0 + 1);
    assert_eq!(book.take(&id, r#"{"on":["dark-mode","x"]}"#, T0 + 2), ApprovalStatus::Denied);
}

#[test]
fn m5_an_expired_approval_fails_and_cannot_be_answered() {
    let mut book = Book::default();
    let id = asked(&mut book, false);
    book.answer(&id, true, false, T0 + 10);
    assert_eq!(book.take(&id, ARGS, T0 + TTL_S), ApprovalStatus::Expired);
    let late = asked(&mut book, false);
    assert!(matches!(book.answer(&late, true, false, T0 + TTL_S + 1), Response::Error { code: ErrorCode::BadRequest, .. }));
    assert!(book.pending(T0 + TTL_S).is_empty(), "expired requests leave the popup list");
}

#[test]
fn m5_a_medium_il_allow_on_an_expert_approval_needs_elevation() {
    let mut book = Book::default();
    let id = asked(&mut book, true);
    assert_eq!(book.answer(&id, true, false, T0 + 1), Response::err(ErrorCode::NeedsElevation));
    assert_eq!(book.take(&id, ARGS, T0 + 2), ApprovalStatus::Pending, "still waiting for Harry");
    assert_eq!(book.answer(&id, true, true, T0 + 3), Response::Answered);
    assert_eq!(book.take(&id, ARGS, T0 + 4), ApprovalStatus::Allowed);
    let other = asked(&mut book, true);
    assert_eq!(book.answer(&other, false, false, T0 + 5), Response::Answered, "anyone may say no");
    assert_eq!(book.take(&other, ARGS, T0 + 6), ApprovalStatus::Denied);
}

#[test]
fn pending_lists_live_requests_and_answers_happen_once() {
    let mut book = Book::default();
    let id = asked(&mut book, false);
    let items = book.pending(T0 + 1);
    assert_eq!(items.len(), 1);
    assert_eq!((items[0].tool.as_str(), items[0].args_json.as_str(), items[0].expires_t), ("tweaks_apply", ARGS, T0 + TTL_S));
    book.answer(&id, false, false, T0 + 2);
    assert!(book.pending(T0 + 2).is_empty());
    assert!(matches!(book.answer(&id, true, false, T0 + 3), Response::Error { code: ErrorCode::BadRequest, .. }));
}

#[test]
fn unknown_tools_are_refused_and_ids_are_random() {
    let mut book = Book::default();
    assert!(matches!(book.ask("a".into(), "format_c", "{}".into(), AgentKind::Other, false, T0), Response::Error { code: ErrorCode::BadRequest, .. }));
    let (a, b) = (new_id().unwrap(), new_id().unwrap());
    assert!(a.len() == 32 && a != b && a.bytes().all(|c| c.is_ascii_hexdigit()));
}

#[test]
fn the_verb_router_answers_through_the_shared_book() {
    let Response::ApprovalId { id } = handle(Request::ApprovalAsk { tool: "tweaks_apply".into(), args_json: "{}".into(), agent: AgentKind::Codex }, false) else { panic!() };
    assert_eq!(handle(Request::ApprovalAnswer { id: id.clone(), allow: true }, false), Response::Answered);
    assert_eq!(handle(Request::ApprovalTake { id, args_json: "{}".into() }, false), Response::ApprovalState { status: ApprovalStatus::Allowed });
}

#[test]
fn an_ask_and_deny_loop_keeps_the_book_bounded_and_the_waiting_request_stays() {
    let mut book = Book::default();
    let first = asked(&mut book, false);
    for _ in 0..1_000 {
        let Response::ApprovalId { id } = book.ask(new_id().unwrap(), "tweaks_apply", "x".repeat(4096), AgentKind::Other, false, T0 + 1) else { panic!("not asked") };
        assert_eq!(book.answer(&id, false, false, T0 + 1), Response::Answered);
    }
    assert!(book.entries.len() <= MAX_ENTRIES, "{} entries", book.entries.len());
    assert_eq!(book.pending(T0 + 2).iter().map(|a| a.id.clone()).collect::<Vec<_>>(), [first], "the oldest answered go first");
}

/// `vbs-off` is in `crates/tweaks/catalog/expert.json`; core's expert_call tests read the catalog itself.
const EXPERT_ARGS: &str = r#"{"on":["dark-mode","vbs-off"]}"#;

fn asked_through_the_router(args_json: &str) -> (String, bool) {
    let Response::ApprovalId { id } = handle(Request::ApprovalAsk { tool: "tweaks_apply".into(), args_json: args_json.into(), agent: AgentKind::Codex }, false) else { panic!("not asked") };
    let Response::Approvals { items } = handle(Request::ApprovalsPending, false) else { panic!("no list") };
    let expert = items.iter().find(|a| a.id == id).expect("listed").expert;
    (id, expert)
}

#[test]
fn security_1_a_tweaks_apply_with_an_expert_tweak_needs_a_high_il_allow() {
    let (id, expert) = asked_through_the_router(EXPERT_ARGS);
    assert!(expert, "the call holds an Expert catalog tweak");
    assert_eq!(handle(Request::ApprovalAnswer { id: id.clone(), allow: true }, false), Response::err(ErrorCode::NeedsElevation), "a Medium-integrity client cannot allow it");
    assert_eq!(handle(Request::ApprovalAnswer { id, allow: true }, true), Response::Answered);
}

#[test]
fn security_1_a_tweaks_apply_with_only_ordinary_tweaks_stays_one_click() {
    let (id, expert) = asked_through_the_router(ARGS);
    assert!(!expert);
    assert_eq!(handle(Request::ApprovalAnswer { id, allow: true }, false), Response::Answered);
}
