//! CUDA presets (plan Q72): user environment variables under HKCU\Environment, then a
//! WM_SETTINGCHANGE broadcast so newly started apps see them. Turning a preset on records the
//! value each key had before (`%LOCALAPPDATA%\Supercharge\cuda-presets.json`); turning it off puts
//! that back (or removes the key), but only while the key still holds the preset's value, so a
//! value Harry or another preset set since is left alone.
//!
//! Values (PyTorch CUDA memory docs, NVIDIA CUDA env docs): `expandable_segments` is never used,
//! it is not supported on Windows. CUDA_CACHE_MAXSIZE tops out at 4 GiB.

use serde_json::{json, Value};
use std::collections::BTreeMap;
use windows_sys::Win32::Foundation::{ERROR_FILE_NOT_FOUND, LPARAM};
use windows_sys::Win32::System::Registry::{RegDeleteKeyValueW, RegGetValueW, RegSetKeyValueW, HKEY_CURRENT_USER, REG_SZ, RRF_NOEXPAND, RRF_RT_REG_EXPAND_SZ, RRF_RT_REG_SZ};
use windows_sys::Win32::UI::WindowsAndMessaging::{SendMessageTimeoutW, HWND_BROADCAST, SMTO_ABORTIFHUNG, WM_SETTINGCHANGE};

pub struct Preset {
    pub id: &'static str,
    pub name: &'static str,
    pub env: &'static [(&'static str, &'static str)],
}

pub const PRESETS: &[Preset] = &[
    Preset { id: "torch_fragmentation", name: "PyTorch: less VRAM fragmentation", env: &[("PYTORCH_CUDA_ALLOC_CONF", "garbage_collection_threshold:0.8,max_split_size_mb:512")] },
    Preset { id: "torch_async_alloc", name: "PyTorch: CUDA async allocator", env: &[("PYTORCH_CUDA_ALLOC_CONF", "backend:cudaMallocAsync")] },
    Preset { id: "cuda_jit_cache", name: "Bigger CUDA shader (JIT) cache, 4 GiB", env: &[("CUDA_CACHE_MAXSIZE", "4294967296")] },
];

/// Key -> the value it had before Supercharger first set it (None: it did not exist).
pub type Before = BTreeMap<String, Option<String>>;

#[derive(Debug, PartialEq)]
pub enum Undo {
    Set(String),
    Delete,
    Leave,
}

/// What turning a preset off does to one key now holding `current`.
pub fn undo(current: Option<&str>, ours: &str, before: Option<&Option<String>>) -> Undo {
    if current != Some(ours) {
        return Undo::Leave;
    }
    match before {
        Some(Some(v)) => Undo::Set(v.clone()),
        _ => Undo::Delete,
    }
}

const ENV: &str = "Environment";

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}

pub fn get_user_env(key: &str) -> Option<String> {
    let (sub, name) = (wide(ENV), wide(key));
    let flags = RRF_RT_REG_SZ | RRF_RT_REG_EXPAND_SZ | RRF_NOEXPAND;
    let mut bytes = 0u32;
    unsafe {
        if RegGetValueW(HKEY_CURRENT_USER, sub.as_ptr(), name.as_ptr(), flags, std::ptr::null_mut(), std::ptr::null_mut(), &mut bytes) != 0 {
            return None;
        }
        let mut buf = vec![0u16; bytes as usize / 2 + 1];
        if RegGetValueW(HKEY_CURRENT_USER, sub.as_ptr(), name.as_ptr(), flags, std::ptr::null_mut(), buf.as_mut_ptr().cast(), &mut bytes) != 0 {
            return None;
        }
        let len = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
        Some(String::from_utf16_lossy(&buf[..len]))
    }
}

pub fn set_user_env(key: &str, value: &str) -> Result<(), String> {
    let (sub, name, data) = (wide(ENV), wide(key), wide(value));
    let r = unsafe { RegSetKeyValueW(HKEY_CURRENT_USER, sub.as_ptr(), name.as_ptr(), REG_SZ, data.as_ptr().cast(), (data.len() * 2) as u32) };
    if r == 0 { Ok(()) } else { Err(format!("cannot set {key} (error {r})")) }
}

pub fn delete_user_env(key: &str) -> Result<(), String> {
    let (sub, name) = (wide(ENV), wide(key));
    let r = unsafe { RegDeleteKeyValueW(HKEY_CURRENT_USER, sub.as_ptr(), name.as_ptr()) };
    if r == 0 || r == ERROR_FILE_NOT_FOUND { Ok(()) } else { Err(format!("cannot remove {key} (error {r})")) }
}

/// Tells Explorer and other running apps that the environment changed.
fn broadcast() {
    let w = wide(ENV);
    let mut res = 0usize;
    unsafe { SendMessageTimeoutW(HWND_BROADCAST, WM_SETTINGCHANGE, 0, w.as_ptr() as LPARAM, SMTO_ABORTIFHUNG, 3000, &mut res) };
}

fn is_on(p: &Preset) -> bool {
    p.env.iter().all(|(k, v)| get_user_env(k).as_deref() == Some(*v))
}

pub fn list() -> Vec<Value> {
    PRESETS
        .iter()
        .map(|p| json!({ "id": p.id, "name": p.name, "env": p.env.iter().map(|(k, v)| json!({ "key": k, "value": v })).collect::<Vec<_>>(), "on": is_on(p) }))
        .collect()
}

pub fn set(id: &str, on: bool) -> Result<(), String> {
    let p = PRESETS.iter().find(|p| p.id == id).ok_or_else(|| format!("unknown preset {id:?}"))?;
    let file = crate::bench::data_file("cuda-presets.json")?;
    let mut before: Before = crate::bench::load_json(&file);
    for (k, v) in p.env {
        let current = get_user_env(k);
        if on {
            before.entry((*k).to_string()).or_insert(current);
            set_user_env(k, v)?;
            continue;
        }
        match undo(current.as_deref(), v, before.get(*k)) {
            Undo::Set(old) => set_user_env(k, &old)?,
            Undo::Delete => delete_user_env(k)?,
            Undo::Leave => continue,
        }
        before.remove(*k);
    }
    crate::bench::save_json(&file, &before)?;
    broadcast();
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn off_restores_what_was_there_and_leaves_changed_values() {
        let ours = "backend:cudaMallocAsync";
        assert_eq!(undo(Some(ours), ours, Some(&None)), Undo::Delete, "did not exist before");
        assert_eq!(undo(Some(ours), ours, Some(&Some("max_split_size_mb:256".into()))), Undo::Set("max_split_size_mb:256".into()));
        assert_eq!(undo(Some(ours), ours, None), Undo::Delete, "no record: ours alone");
        assert_eq!(undo(Some("harry's own"), ours, Some(&None)), Undo::Leave);
        assert_eq!(undo(None, ours, Some(&None)), Undo::Leave, "already gone");
        assert!(PRESETS.iter().all(|p| p.env.iter().all(|(_, v)| !v.contains("expandable_segments"))));
    }

    #[test]
    fn live_user_env_round_trip_with_a_throwaway_name() {
        let key = format!("SUPERCHARGE_TEST_{}", std::process::id());
        assert_eq!(get_user_env(&key), None);
        set_user_env(&key, "a,b:1").unwrap();
        assert_eq!(get_user_env(&key).as_deref(), Some("a,b:1"));
        delete_user_env(&key).unwrap();
        assert_eq!(get_user_env(&key), None);
        delete_user_env(&key).unwrap(); // removing a missing key is fine
        println!("presets now: {}", Value::from(list()));
    }
}
