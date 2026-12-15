//! PKCE and the loopback redirect listener shared by both sign-ins (oauth manual section 3):
//! S256 only, a 64-byte verifier, 127.0.0.1 only, one path, a two-minute window. A callback with
//! a wrong state or no code gets a 400 page and the listener stays open, so a stray request
//! cannot abort a real sign-in.

use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine;
use sha2::{Digest, Sha256};
use std::time::Duration;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};

pub const WINDOW: Duration = Duration::from_secs(120);

pub struct Pkce {
    pub verifier: String,
    pub challenge: String,
}

pub fn random_b64(n: usize) -> String {
    let mut b = vec![0u8; n];
    getrandom::fill(&mut b).expect("system random");
    URL_SAFE_NO_PAD.encode(b)
}

pub fn challenge(verifier: &str) -> String {
    URL_SAFE_NO_PAD.encode(Sha256::digest(verifier.as_bytes()))
}

pub fn pkce() -> Pkce {
    let verifier = random_b64(64);
    Pkce { challenge: challenge(&verifier), verifier }
}

/// The first of `ports` that is free on 127.0.0.1 (`0` asks Windows for any free port).
pub async fn bind(ports: &[u16]) -> std::io::Result<TcpListener> {
    let mut last = std::io::Error::other("no port given");
    for &p in ports {
        match TcpListener::bind(("127.0.0.1", p)).await {
            Ok(l) => return Ok(l),
            Err(e) => last = e,
        }
    }
    Err(last)
}

/// The system browser, never a webview: the sign-in happens where Harry's session and 2FA live.
pub fn open_browser(url: &str) -> Result<(), String> {
    tauri_plugin_opener::open_url(url, None::<&str>).map_err(|e| format!("Could not open your browser: {e}"))
}

fn page(title: &str, body: &str) -> String {
    format!("<!doctype html><meta charset=utf-8><title>Supercharger</title><body style=\"font:16px system-ui;background:#0b0b0c;color:#eee;display:grid;place-items:center;height:90vh\"><div><h1 style=\"font-size:20px\">{title}</h1><p>{body}</p></div>")
}

async fn reply(s: &mut TcpStream, status: &str, html: &str) {
    let head = format!("HTTP/1.1 {status}\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", html.len());
    let _ = s.write_all(head.as_bytes()).await;
    let _ = s.write_all(html.as_bytes()).await;
    let _ = s.shutdown().await;
}

/// The request target (`/callback?code=…`) of one GET, read up to the end of its head.
async fn target(s: &mut TcpStream) -> Option<String> {
    let mut buf = Vec::new();
    let mut chunk = [0u8; 2048];
    while !buf.windows(4).any(|w| w == b"\r\n\r\n") && buf.len() < 16 * 1024 {
        let n = s.read(&mut chunk).await.ok()?;
        if n == 0 {
            break;
        }
        buf.extend_from_slice(&chunk[..n]);
    }
    String::from_utf8_lossy(&buf).lines().next()?.split(' ').nth(1).map(str::to_string)
}

enum Seen {
    Code(String),
    Declined,
    Ignore,
}

async fn handle(s: &mut TcpStream, path: &str, state: &str) -> Seen {
    let Some(t) = target(s).await else { return Seen::Ignore };
    let Ok(url) = reqwest::Url::parse(&format!("http://localhost{t}")) else { return Seen::Ignore };
    if url.path() != path {
        reply(s, "404 Not Found", &page("Not found", "")).await;
        return Seen::Ignore;
    }
    let get = |k: &str| url.query_pairs().find(|(n, _)| n == k).map(|(_, v)| v.into_owned());
    let state_ok = get("state").as_deref() == Some(state);
    if state_ok && get("error").is_some() {
        reply(s, "200 OK", &page("Sign-in cancelled", "You can close this tab and go back to Supercharger.")).await;
        return Seen::Declined;
    }
    match get("code").filter(|c| !c.is_empty() && state_ok) {
        Some(code) => {
            reply(s, "200 OK", &page("Signed in", "You can close this tab and go back to Supercharger.")).await;
            Seen::Code(code)
        }
        None => {
            reply(s, "400 Bad Request", &page("This sign-in link does not match", "Go back to Supercharger and press Sign in again.")).await;
            Seen::Ignore
        }
    }
}

/// Waits for the redirect carrying `state` and returns its code. Closes on the first match, a
/// decline, or when `window` runs out.
pub async fn wait_code(listener: TcpListener, path: &str, state: String, window: Duration) -> Result<String, String> {
    let wait = async {
        loop {
            let Ok((mut s, _)) = listener.accept().await else { continue };
            // Browsers open spare sockets that may never send a request; do not wait on one.
            match tokio::time::timeout(Duration::from_secs(3), handle(&mut s, path, &state)).await {
                Ok(Seen::Code(c)) => return Ok(c),
                Ok(Seen::Declined) => return Err("Sign-in was declined in the browser.".to_string()),
                _ => {}
            }
        }
    };
    tokio::time::timeout(window, wait).await.unwrap_or_else(|_| Err("Sign-in timed out. Press Sign in to try again.".into()))
}

#[cfg(test)]
#[path = "tests/loopback.rs"]
mod tests;
