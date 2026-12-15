//! Ollama model view (plan Q91): installed models from `/api/tags`, loaded ones and their VRAM
//! from `/api/ps`, over plain HTTP/1.0 to 127.0.0.1:11434 with short timeouts. A model with
//! `vramBytes` 0 is not loaded; loaded with less VRAM than its size means part of it runs on CPU.
// ponytail: fixed default port; read OLLAMA_HOST when someone moves it.

use serde_json::{json, Value};
use std::io::{Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::time::Duration;

const ADDR: &str = "127.0.0.1:11434";

fn get(path: &str) -> Option<Value> {
    let addr: SocketAddr = ADDR.parse().ok()?;
    let mut s = TcpStream::connect_timeout(&addr, Duration::from_millis(300)).ok()?;
    s.set_read_timeout(Some(Duration::from_secs(2))).ok()?;
    write!(s, "GET {path} HTTP/1.0\r\nHost: 127.0.0.1\r\n\r\n").ok()?;
    let mut body = Vec::new();
    s.read_to_end(&mut body).ok()?;
    let text = String::from_utf8_lossy(&body);
    let (head, rest) = text.split_once("\r\n\r\n")?;
    head.lines().next()?.contains(" 200 ").then(|| serde_json::from_str(rest).ok())?
}

/// `[{name, sizeBytes, vramBytes}]` from the two Ollama replies.
pub fn merge(tags: &Value, ps: Option<&Value>) -> Vec<Value> {
    let loaded: std::collections::HashMap<&str, u64> = ps
        .and_then(|p| p["models"].as_array())
        .map(|a| a.iter().filter_map(|m| Some((m["name"].as_str()?, m["size_vram"].as_u64().unwrap_or(0)))).collect())
        .unwrap_or_default();
    tags["models"]
        .as_array()
        .map(|a| {
            a.iter()
                .filter_map(|m| {
                    let name = m["name"].as_str()?;
                    Some(json!({ "name": name, "sizeBytes": m["size"].as_u64().unwrap_or(0), "vramBytes": loaded.get(name).copied().unwrap_or(0) }))
                })
                .collect()
        })
        .unwrap_or_default()
}

pub fn info() -> Value {
    match get("/api/tags") {
        None => json!({ "running": false, "models": [] }),
        Some(tags) => json!({ "running": true, "models": merge(&tags, get("/api/ps").as_ref()) }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn loaded_models_carry_their_vram_and_others_zero() {
        let tags = json!({ "models": [{ "name": "qwen3:8b", "size": 5_200_000_000u64 }, { "name": "llama3.2:3b", "size": 2_000_000_000u64 }] });
        let ps = json!({ "models": [{ "name": "qwen3:8b", "size": 6_000_000_000u64, "size_vram": 4_500_000_000u64 }] });
        let m = merge(&tags, Some(&ps));
        assert_eq!(m[0], json!({ "name": "qwen3:8b", "sizeBytes": 5_200_000_000u64, "vramBytes": 4_500_000_000u64 }));
        assert_eq!(m[1]["vramBytes"], 0);
        assert_eq!(merge(&tags, None)[0]["vramBytes"], 0);
        assert!(merge(&json!({}), None).is_empty());
    }
}
