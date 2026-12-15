use super::*;
use std::io::Write;
use std::net::TcpStream;
use std::time::Duration;

fn get(port: u16, target: &str) -> String {
    let mut s = TcpStream::connect(("127.0.0.1", port)).unwrap();
    write!(s, "GET {target} HTTP/1.1\r\nHost: localhost:{port}\r\n\r\n").unwrap();
    let mut out = String::new();
    std::io::Read::read_to_string(&mut s, &mut out).unwrap();
    out
}

#[test]
fn s256_matches_the_rfc_7636_vector() {
    assert_eq!(challenge("dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk"), "E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM");
}

#[test]
fn the_verifier_is_64_random_bytes_base64url() {
    let p = pkce();
    assert_eq!(p.verifier.len(), 86, "64 bytes, base64url without padding");
    assert!(p.verifier.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_'));
    assert_eq!(p.challenge, challenge(&p.verifier));
    assert_ne!(pkce().verifier, p.verifier);
}

#[test]
fn a1_a_state_mismatch_keeps_the_sign_in_listener_open() {
    tauri::async_runtime::block_on(async {
        let listener = bind(&[0]).await.unwrap();
        let port = listener.local_addr().unwrap().port();
        let wait = tauri::async_runtime::spawn(wait_code(listener, "/callback", "RIGHT".into(), Duration::from_secs(20)));
        let client = std::thread::spawn(move || {
            let stray = get(port, "/favicon.ico");
            let wrong = get(port, "/callback?code=evil&state=WRONG");
            let missing = get(port, "/callback?state=RIGHT");
            let good = get(port, "/callback?code=good-code&state=RIGHT");
            (stray, wrong, missing, good)
        });
        let code = wait.await.unwrap();
        let (stray, wrong, missing, good) = client.join().unwrap();
        assert!(stray.starts_with("HTTP/1.1 404"), "{stray}");
        assert!(wrong.starts_with("HTTP/1.1 400"), "{wrong}");
        assert!(missing.starts_with("HTTP/1.1 400"), "{missing}");
        assert!(good.starts_with("HTTP/1.1 200"), "{good}");
        assert_eq!(code.unwrap(), "good-code");
    });
}

#[test]
fn a_declined_sign_in_closes_the_listener_with_a_message() {
    tauri::async_runtime::block_on(async {
        let listener = bind(&[0]).await.unwrap();
        let port = listener.local_addr().unwrap().port();
        let wait = tauri::async_runtime::spawn(wait_code(listener, "/callback", "S".into(), Duration::from_secs(20)));
        let page = std::thread::spawn(move || get(port, "/callback?error=access_denied&state=S")).join().unwrap();
        assert!(page.starts_with("HTTP/1.1 200"));
        assert!(wait.await.unwrap().unwrap_err().contains("declined"));
    });
}

#[test]
fn the_window_closes_after_its_time() {
    tauri::async_runtime::block_on(async {
        let listener = bind(&[0]).await.unwrap();
        let err = wait_code(listener, "/callback", "S".into(), Duration::from_millis(200)).await.unwrap_err();
        assert!(err.contains("timed out"), "{err}");
    });
}
