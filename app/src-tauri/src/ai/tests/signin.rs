use super::*;
use crate::ai::loopback::{bind, wait_code};
use std::future::pending;
use std::time::Duration;
use tauri::async_runtime::{block_on, spawn};
use tokio::net::TcpListener;
use tokio::time::sleep;

type Waiting = tauri::async_runtime::JoinHandle<Result<(), String>>;

async fn busy_within_a_second(s: &SignIns, i: usize) {
    for _ in 0..200 {
        if s.busy(i) {
            return;
        }
        sleep(Duration::from_millis(5)).await;
    }
    panic!("sign-in {i} never became busy");
}

fn waiting(s: &Arc<SignIns>, i: usize) -> Waiting {
    let s = s.clone();
    spawn(async move { s.run(i, pending::<Result<(), String>>()).await })
}

#[test]
fn s26_cancel_ends_the_wait_with_a_message_and_clears_the_busy_flag() {
    block_on(async {
        let s = Arc::new(SignIns::new());
        let run = waiting(&s, 0);
        busy_within_a_second(&s, 0).await;
        assert!(s.cancel(0).await, "a waiting sign-in is cancelled");
        assert_eq!(run.await.unwrap(), Err("Sign-in cancelled.".to_string()));
        assert!(!s.busy(0));
    });
}

#[test]
fn s26_a_new_sign_in_starts_right_after_a_cancel_and_the_port_is_free() {
    block_on(async {
        let s = Arc::new(SignIns::new());
        let listener = bind(&[0]).await.unwrap();
        let port = listener.local_addr().unwrap().port();
        let run = {
            let s = s.clone();
            spawn(async move { s.run(1, async move { wait_code(listener, "/callback", "S".into(), Duration::from_secs(20)).await.map(|_| ()) }).await })
        };
        busy_within_a_second(&s, 1).await;
        assert!(s.cancel(1).await);
        assert_eq!(run.await.unwrap(), Err(CANCELLED.to_string()));
        TcpListener::bind(("127.0.0.1", port)).await.expect("the listener port is free again right after a cancel");
        assert_eq!(s.run(1, async { Ok(()) }).await, Ok(()), "a new sign-in may start at once");
    });
}

#[test]
fn s26_a_cancel_with_nothing_waiting_changes_nothing_and_cannot_cancel_a_later_sign_in() {
    block_on(async {
        let s = Arc::new(SignIns::new());
        assert!(!s.cancel(0).await, "nothing was waiting");
        assert!(!s.busy(0));
        let later = s.run(0, async {
            sleep(Duration::from_millis(50)).await;
            Ok(())
        });
        assert_eq!(later.await, Ok(()), "the stale cancel did not reach the next sign-in");
        assert!(!s.cancel(0).await, "a finished sign-in cannot be cancelled either");
    });
}

#[test]
fn s26_cancelling_one_provider_leaves_the_other_waiting() {
    block_on(async {
        let s = Arc::new(SignIns::new());
        let claude = waiting(&s, 0);
        let chatgpt = waiting(&s, 1);
        busy_within_a_second(&s, 0).await;
        busy_within_a_second(&s, 1).await;
        assert!(s.cancel(0).await);
        assert_eq!(claude.await.unwrap(), Err(CANCELLED.to_string()));
        assert!(s.busy(1), "ChatGPT is still waiting");
        assert!(s.cancel(1).await);
        assert_eq!(chatgpt.await.unwrap(), Err(CANCELLED.to_string()));
    });
}

#[test]
fn s26_a_second_sign_in_while_one_waits_is_refused_and_keeps_the_first_alive() {
    block_on(async {
        let s = Arc::new(SignIns::new());
        let first = waiting(&s, 0);
        busy_within_a_second(&s, 0).await;
        assert_eq!(s.run(0, async { Ok(()) }).await, Err(ALREADY_OPEN.to_string()));
        assert!(s.busy(0), "the refused call must not clear the first sign-in's flag");
        assert!(s.cancel(0).await);
        assert_eq!(first.await.unwrap(), Err(CANCELLED.to_string()));
    });
}
