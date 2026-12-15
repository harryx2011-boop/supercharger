use super::*;
use crate::ai::testutil::temp_dir;
use serde_json::{json, Value};

#[test]
fn a_saved_blob_is_encrypted_on_disk_and_reads_back() {
    let dir = temp_dir("vault");
    let v = json!({ "session": { "accessToken": "at-SECRET-123" } });
    save(&dir, "claude", &v).unwrap();
    let raw = std::fs::read(dir.join("claude.bin")).unwrap();
    assert!(!String::from_utf8_lossy(&raw).contains("SECRET"), "the file holds DPAPI ciphertext, not JSON");
    assert_eq!(load::<Value>(&dir, "claude"), Some(v));
    remove(&dir, "claude");
    assert_eq!(load::<Value>(&dir, "claude"), None);
}

#[test]
fn an_unreadable_blob_reads_as_signed_out() {
    let dir = temp_dir("vault-bad");
    std::fs::write(dir.join("chatgpt.bin"), b"not dpapi").unwrap();
    assert_eq!(load::<Value>(&dir, "chatgpt"), None);
    assert_eq!(load::<Value>(&dir, "missing"), None);
}
