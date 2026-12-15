use std::path::{Path, PathBuf};

use super::{apply, Op, Req, Sched};
use crate::tools::tasks::parse::Task;

struct Fake {
    listing: Vec<&'static str>,
    xml: Result<String, String>,
    calls: Vec<String>,
    dir: PathBuf,
    files_at_delete: Option<usize>,
    fail_delete: Option<bool>,
}

impl Fake {
    fn new(listing: &[&'static str], dir: &Path) -> Self {
        Fake { listing: listing.to_vec(), xml: Ok("<?xml version=\"1.0\"?><Task><Settings/></Task>".into()), calls: vec![], dir: dir.to_path_buf(), files_at_delete: None, fail_delete: None }
    }
}

impl Sched for Fake {
    fn list(&mut self) -> Result<Vec<Task>, String> {
        Ok(self
            .listing
            .iter()
            .map(|p| Task { path: p.to_string(), name: p.rsplit('\\').next().unwrap().into(), folder: "\\".into(), state: "Ready".into(), enabled: true, last_run: None, last_result: None, next_run: None, author: None })
            .collect())
    }
    fn export(&mut self, path: &str) -> Result<String, String> {
        self.calls.push(format!("export {path}"));
        self.xml.clone()
    }
    fn run(&mut self, args: &[String]) -> Result<(), String> {
        self.calls.push(args.join(" "));
        if args[0] == "/delete" {
            self.files_at_delete = Some(std::fs::read_dir(&self.dir).unwrap().count());
            if let Some(gone) = self.fail_delete {
                if gone {
                    self.listing.clear();
                }
                return Err("schtasks: the delete stopped part way".into());
            }
        }
        Ok(())
    }
}

fn req(op: Op, path: &str, backup: Option<&str>) -> Req {
    Req { op, path: path.into(), backup: backup.map(String::from) }
}

fn scratch(tag: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("supercharge-tasks-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn utf16(path: &Path) -> String {
    let b = std::fs::read(path).unwrap();
    assert_eq!(&b[..2], [0xff, 0xfe], "UTF-16 LE with a byte-order mark, as Task Scheduler writes it");
    String::from_utf16(&b[2..].as_chunks::<2>().0.iter().map(|c| u16::from_le_bytes(*c)).collect::<Vec<_>>()).unwrap()
}

#[test]
fn s13_a_path_that_is_not_listed_writes_ok_false_and_changes_nothing() {
    let dir = scratch("s13");
    for op in [Op::Delete, Op::Run, Op::End, Op::Enable, Op::Disable] {
        let mut s = Fake::new(&[r"\Vendor\Sync"], &dir);
        let v = apply(&mut s, &dir, &req(op, r"\Vendor\Missing", None), 10);
        assert_eq!(v["ok"], false, "{op:?}");
        assert!(v["message"].as_str().unwrap().contains("not a scheduled task"), "{v}");
        assert!(s.calls.is_empty(), "{op:?} touched the system: {:?}", s.calls);
    }
    assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 0, "no backup either");
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn the_listed_spelling_is_what_reaches_schtasks() {
    let dir = scratch("case");
    let mut s = Fake::new(&[r"\Vendor\Sync"], &dir);
    let v = apply(&mut s, &dir, &req(Op::Disable, r"\vendor\SYNC", None), 10);
    assert_eq!(v["ok"], true, "{v}");
    assert_eq!(s.calls, [r"/change /tn \Vendor\Sync /disable"]);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn s14_delete_saves_the_task_xml_first_and_restore_re_creates_it_from_there() {
    let dir = scratch("s14");
    let mut s = Fake::new(&[r"\Vendor\Sync"], &dir);
    let v = apply(&mut s, &dir, &req(Op::Delete, r"\Vendor\Sync", None), 1_700_000_000);
    assert_eq!(v["ok"], true, "{v}");
    assert_eq!(s.calls, [r"export \Vendor\Sync".to_string(), r"/delete /tn \Vendor\Sync /f".into()]);
    assert_eq!(s.files_at_delete, Some(1), "the backup file existed when the delete ran");
    let name = v["backup"].as_str().unwrap().to_string();
    assert_eq!(utf16(&dir.join(&name)), s.xml.clone().unwrap());

    let mut gone = Fake::new(&[], &dir);
    let r = apply(&mut gone, &dir, &req(Op::Restore, r"\Vendor\Sync", Some(&name)), 1_700_000_100);
    assert_eq!(r["ok"], true, "{r}");
    assert_eq!(gone.calls, [format!(r"/create /tn \Vendor\Sync /xml {}", dir.join(&name).display())]);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn a_failed_or_empty_backup_stops_the_delete() {
    let dir = scratch("nobackup");
    for xml in [Err("access denied".to_string()), Ok(String::new()), Ok("not xml".into())] {
        let mut s = Fake::new(&[r"\Vendor\Sync"], &dir);
        s.xml = xml;
        let v = apply(&mut s, &dir, &req(Op::Delete, r"\Vendor\Sync", None), 5);
        assert_eq!(v["ok"], false);
        assert!(v["message"].as_str().unwrap().contains("nothing was deleted"), "{v}");
        assert_eq!(s.calls, [r"export \Vendor\Sync"]);
    }
    assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 0);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn restore_refuses_a_live_task_a_foreign_backup_and_a_missing_file() {
    let dir = scratch("restore");
    let mut s = Fake::new(&[r"\Vendor\Sync"], &dir);
    let name = apply(&mut s, &dir, &req(Op::Delete, r"\Vendor\Sync", None), 9)["backup"].as_str().unwrap().to_string();

    let mut live = Fake::new(&[r"\Vendor\Sync"], &dir);
    assert_eq!(apply(&mut live, &dir, &req(Op::Restore, r"\Vendor\Sync", Some(&name)), 10)["ok"], false);
    let mut other = Fake::new(&[], &dir);
    assert_eq!(apply(&mut other, &dir, &req(Op::Restore, r"\Vendor\Other", Some(&name)), 10)["ok"], false);
    std::fs::remove_file(dir.join(&name)).unwrap();
    let mut missing = Fake::new(&[], &dir);
    assert_eq!(apply(&mut missing, &dir, &req(Op::Restore, r"\Vendor\Sync", Some(&name)), 10)["ok"], false);
    assert!(live.calls.is_empty() && other.calls.is_empty() && missing.calls.is_empty());
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn a_delete_that_errors_after_removing_the_task_keeps_the_backup() {
    let dir = scratch("half-gone");
    let mut s = Fake { fail_delete: Some(true), ..Fake::new(&[r"\Vendor\Updater"], &dir) };
    let out = apply(&mut s, &dir, &req(Op::Delete, r"\Vendor\Updater", None), 7);
    assert_eq!(out["ok"], false, "{out}");
    assert!(out["message"].as_str().unwrap().contains("kept"), "{out}");
    assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 1, "the task is gone, so its backup must stay");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_delete_that_errors_and_leaves_the_task_removes_the_backup() {
    let dir = scratch("half-kept");
    let mut s = Fake { fail_delete: Some(false), ..Fake::new(&[r"\Vendor\Updater"], &dir) };
    let out = apply(&mut s, &dir, &req(Op::Delete, r"\Vendor\Updater", None), 7);
    assert_eq!(out["ok"], false, "{out}");
    assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 0, "the task is still there, so no stray backup");
    let _ = std::fs::remove_dir_all(&dir);
}
