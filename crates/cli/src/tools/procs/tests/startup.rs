use super::*;
use winreg::enums::HKEY_CURRENT_USER;
use winreg::{RegKey, RegValue};

#[test]
fn startup_approved_bytes_match_windows_task_manager() {
    assert_eq!(encode(true, 0x0102_0304_0506_0708), [2, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
    assert_eq!(encode(false, 0x0102_0304_0506_0708), [3, 0, 0, 0, 8, 7, 6, 5, 4, 3, 2, 1]);
    assert!(approved(None), "no StartupApproved value means enabled");
    for on in [&[2u8, 0, 0, 0][..], &[6, 0, 0, 0], &[]] {
        assert!(approved(Some(on)), "{on:?}");
    }
    for off in [&[3u8, 0, 0, 0][..], &[7, 0, 0, 0], &[1]] {
        assert!(!approved(Some(off)), "{off:?}");
    }
}

#[test]
fn ids_are_stable_fnv_hashes_of_location_and_name() {
    assert_eq!(fnv(b""), "cbf29ce484222325");
    assert_eq!(fnv(b"a"), "af63dc4c8601ec8c");
    assert_eq!(id_of("HKCU Run", "Discord"), id_of("HKCU Run", "Discord"));
    assert_ne!(id_of("HKCU Run", "Discord"), id_of("HKLM Run", "Discord"));
    assert!(valid_id(&id_of("HKCU Run", "x")) && !valid_id("abc") && !valid_id("zzzzzzzzzzzzzzzz"));
}

#[test]
fn the_program_is_read_out_of_a_startup_command() {
    assert_eq!(exe_of(r#""C:\Program Files\X\x.exe" --min"#), Some(r"C:\Program Files\X\x.exe".into()));
    assert_eq!(exe_of(r"C:\X\y.EXE -a"), Some(r"C:\X\y.EXE".into()));
    let windir = std::env::var("windir").unwrap();
    assert_eq!(exe_of(r"%windir%\explorer.exe"), Some(format!(r"{windir}\explorer.exe").into()));
    assert_eq!(exe_of(""), None);
}

struct TempKey(String);

impl Drop for TempKey {
    fn drop(&mut self) {
        let _ = RegKey::predef(HKEY_CURRENT_USER).delete_subkey_all(&self.0);
    }
}

fn test_sources(base: &str, folder: &std::path::Path) -> Vec<Source> {
    vec![
        Source { location: "Test Run", hive: HKEY_CURRENT_USER, items: Items::Run(format!(r"{base}\Run")), approved: format!(r"{base}\Approved\Run"), admin: false },
        Source { location: "Test Folder", hive: HKEY_CURRENT_USER, items: Items::Folder(folder.into()), approved: format!(r"{base}\Approved\StartupFolder"), admin: false },
        Source { location: "Test Admin", hive: HKEY_CURRENT_USER, items: Items::Run(format!(r"{base}\AdminRun")), approved: format!(r"{base}\Approved\AdminRun"), admin: true },
    ]
}

#[test]
fn list_and_toggle_against_a_temp_hkcu_key() {
    let base = format!(r"Software\SuperchargeTest-{}", std::process::id());
    let _cleanup = TempKey(base.clone());
    let cu = RegKey::predef(HKEY_CURRENT_USER);
    let (run, _) = cu.create_subkey(format!(r"{base}\Run")).unwrap();
    let windir = std::env::var("windir").unwrap();
    run.set_value("Alpha", &format!(r#""{windir}\explorer.exe" /x"#)).unwrap();
    run.set_value("Beta", &r"C:\nope\b.exe").unwrap();
    let (approved_key, _) = cu.create_subkey(format!(r"{base}\Approved\Run")).unwrap();
    approved_key.set_raw_value("Beta", &RegValue { bytes: encode(false, 1).to_vec().into(), vtype: winreg::enums::REG_BINARY }).unwrap();
    let (admin, _) = cu.create_subkey(format!(r"{base}\AdminRun")).unwrap();
    admin.set_value("Gamma", &r"C:\g.exe").unwrap();
    let folder = std::env::temp_dir().join(format!("supercharge-startup-test-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(folder.join("Tool.lnk"), b"").unwrap();
    std::fs::write(folder.join("desktop.ini"), b"").unwrap();
    let sources = test_sources(&base, &folder);

    let list = list_in(&sources);
    let by = |n: &str| list.iter().find(|e| e.name == n).unwrap_or_else(|| panic!("{n} missing from {list:?}"));
    assert_eq!(list.len(), 4, "{list:?}");
    assert!(by("Alpha").enabled && by("Alpha").publisher.as_deref() == Some("Microsoft Corporation"));
    assert!(!by("Beta").enabled && by("Beta").publisher.is_none());
    assert!(by("Tool").enabled && by("Tool").location == "Test Folder" && by("Tool").command.ends_with("Tool.lnk"));
    assert!(by("Gamma").needs_admin && !by("Alpha").needs_admin);
    assert_eq!(by("Alpha").id, id_of("Test Run", "Alpha"));

    assert_eq!(toggle_in(&sources, &by("Alpha").id, false, false), Outcome::done());
    assert_eq!(approved_key.get_raw_value("Alpha").unwrap().bytes[0], 3);
    assert_eq!(toggle_in(&sources, &by("Beta").id, true, false), Outcome::done());
    assert_eq!(&*approved_key.get_raw_value("Beta").unwrap().bytes, &encode(true, 0)[..]);
    assert_eq!(toggle_in(&sources, &by("Tool").id, false, false), Outcome::done());
    let after = list_in(&sources);
    assert!(after.iter().all(|e| e.enabled == (e.name == "Beta" || e.name == "Gamma")), "{after:?}");
    assert_eq!(toggle_in(&sources, &by("Gamma").id, false, false), Outcome::needs_admin());
    assert!(!toggle_in(&sources, "0000000000000000", true, false).ok, "an id the CLI cannot find itself is refused");
    let json = by("Alpha").to_json();
    assert!(json["id"].is_string() && json["needsAdmin"] == false && json["enabled"] == true && json["location"] == "Test Run", "{json}");
    std::fs::remove_dir_all(&folder).unwrap();
}

#[test]
fn live_startup_list_on_this_pc_is_read_only() {
    let list = list();
    assert!(list.iter().all(|e| valid_id(&e.id) && !e.name.is_empty()));
    let ids: std::collections::HashSet<_> = list.iter().map(|e| &e.id).collect();
    assert_eq!(ids.len(), list.len(), "ids are unique");
    println!(
        "startup entries: {} ({} enabled): {:?}",
        list.len(),
        list.iter().filter(|e| e.enabled).count(),
        list.iter().map(|e| (&e.name, e.location, e.enabled)).collect::<Vec<_>>()
    );
}
