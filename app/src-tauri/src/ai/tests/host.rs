use super::*;

#[test]
fn an_answer_reaches_the_waiting_call_once() {
    let (tx, mut rx) = oneshot::channel();
    jobs(|j| j.insert("job-a".into(), Job { handle: None, answers: HashMap::from([("call-1".to_string(), tx)]) }));
    assert!(!answer("job-a", "call-2", true), "another call id is not this call");
    assert!(answer("job-a", "call-1", true));
    assert_eq!(rx.try_recv(), Ok(true));
    assert!(!answer("job-a", "call-1", false), "an answer is taken once");
    assert!(!answer("no-such-job", "call-1", true));
    jobs(|j| j.remove("job-a"));
}

#[test]
fn an_inline_ask_nobody_answers_is_denied_after_the_wait() {
    let (_tx, rx) = oneshot::channel::<bool>();
    let r = tauri::async_runtime::block_on(answered(rx, Duration::from_millis(20)));
    assert!(r.unwrap_err().contains("No answer"), "a job never hangs on a missing answer");
    let (tx, rx) = oneshot::channel();
    tx.send(true).unwrap();
    assert_eq!(tauri::async_runtime::block_on(answered(rx, Duration::from_secs(5))), Ok(()));
    let (tx, rx) = oneshot::channel();
    drop(tx);
    assert_eq!(tauri::async_runtime::block_on(answered(rx, Duration::from_secs(5))), Err(DECLINED.into()));
    assert_eq!(ASK_WAIT, Duration::from_secs(120), "the same wait agents get");
}
