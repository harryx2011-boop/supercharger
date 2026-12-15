use super::*;
use crate::storage::walk::tests::scratch;
use std::cell::RefCell;
use std::fs;
use std::os::windows::fs::MetadataExt;
use std::path::PathBuf;

fn fill(d: &Path) {
    fs::create_dir_all(d.join(r"maps\big")).unwrap();
    fs::write(d.join("game.exe"), vec![7u8; 30_000]).unwrap();
    fs::write(d.join(r"maps\big\level.pak"), vec![9u8; 70_000]).unwrap();
}

fn is_junction(d: &Path) -> bool {
    fs::symlink_metadata(d).unwrap().file_attributes() & 0x400 != 0
}

fn junction_move(tag: &str) -> (PathBuf, PathBuf, PathBuf, PathBuf) {
    let (base, other) = (scratch(tag), scratch(&format!("{tag}-to")));
    let (from, to) = (base.join("Game"), other.join("Game"));
    fill(&from);
    move_to(&from, &to, None, &|| Ok(()), &Progress::default()).unwrap();
    (base, other, from, to)
}

fn locked(file: &Path) -> fs::File {
    use std::os::windows::fs::OpenOptionsExt;
    fs::OpenOptions::new().read(true).share_mode(0).open(file).unwrap()
}

#[test]
fn c5_a_game_folder_moves_to_a_junction_and_back() {
    let (base, other) = (scratch("big-move"), scratch("big-move-to"));
    let (from, to) = (base.join("Game"), other.join("Game"));
    fill(&from);
    let recorded = RefCell::new(0);
    let add = || {
        *recorded.borrow_mut() += 1;
        Ok(())
    };
    move_to(&from, &to, None, &add, &Progress::default()).unwrap();
    assert_eq!(*recorded.borrow(), 1);
    assert!(is_junction(&from), "the old path is a junction now");
    assert_eq!(fs::read(from.join(r"maps\big\level.pak")).unwrap().len(), 70_000, "the game still finds its files at the old path");
    assert_eq!(stats(&to).unwrap(), (2, 100_000));
    let drop = || {
        *recorded.borrow_mut() -= 1;
        Ok(())
    };
    move_back(&from, &to, None, &drop, &Progress::default()).unwrap();
    assert_eq!(*recorded.borrow(), 0);
    assert!(!is_junction(&from));
    assert_eq!(stats(&from).unwrap(), (2, 100_000));
    assert!(!to.exists(), "the moved copy is gone");
    let _ = fs::remove_dir_all(&base);
    let _ = fs::remove_dir_all(&other);
}

#[test]
fn c5_a_model_folder_moves_through_its_setting_and_back() {
    let (base, other) = (scratch("big-set"), scratch("big-set-to"));
    let (from, to) = (base.join("models"), other.join("models"));
    fill(&from);
    let setting = RefCell::new(PathBuf::from(&from));
    let set = |p: &Path| {
        *setting.borrow_mut() = p.to_path_buf();
        Ok(())
    };
    move_to(&from, &to, Some(&set), &|| Ok(()), &Progress::default()).unwrap();
    assert_eq!(*setting.borrow(), to);
    assert!(!from.exists(), "the old copy is removed after the switch");
    move_back(&from, &to, Some(&set), &|| Ok(()), &Progress::default()).unwrap();
    assert_eq!(*setting.borrow(), from);
    assert_eq!(stats(&from).unwrap(), (2, 100_000));
    assert!(!to.exists());
    let _ = fs::remove_dir_all(&base);
    let _ = fs::remove_dir_all(&other);
}

#[test]
fn c5_move_back_refuses_files_already_at_the_old_path_and_deletes_nothing() {
    let (base, other) = (scratch("big-back-busy"), scratch("big-back-busy-to"));
    let (from, to) = (base.join("hub"), other.join("hub"));
    fill(&from);
    let setting = RefCell::new(PathBuf::from(&from));
    let set = |p: &Path| {
        *setting.borrow_mut() = p.to_path_buf();
        Ok(())
    };
    move_to(&from, &to, Some(&set), &|| Ok(()), &Progress::default()).unwrap();
    fs::create_dir_all(&from).unwrap();
    fs::write(from.join("new-download.bin"), vec![1u8; 5_000]).unwrap();
    let err = move_back(&from, &to, Some(&set), &|| panic!("never forgotten"), &Progress::default()).unwrap_err();
    assert!(err.contains("files in it"), "{err}");
    assert_eq!(stats(&from).unwrap(), (1, 5_000), "the new file is kept and nothing was copied over it");
    assert_eq!((stats(&to).unwrap(), setting.borrow().clone()), ((2, 100_000), to.clone()), "the moved copy and the setting stay");
    let (gbase, gother, gfrom, gto) = junction_move("big-back-busy-game");
    fs::remove_dir(&gfrom).unwrap();
    fs::create_dir_all(&gfrom).unwrap();
    fs::write(gfrom.join("save.dat"), b"mine").unwrap();
    assert!(move_back(&gfrom, &gto, None, &|| panic!("never forgotten"), &Progress::default()).unwrap_err().contains("files in it"));
    assert_eq!((fs::read(gfrom.join("save.dat")).unwrap(), stats(&gto).unwrap()), (b"mine".to_vec(), (2, 100_000)));
    for d in [base, other, gbase, gother] {
        let _ = fs::remove_dir_all(d);
    }
}

#[test]
fn c5_a_failed_copy_back_removes_only_what_it_copied() {
    let (base, other, from, to) = junction_move("big-back-fail");
    let lock = locked(&to.join(r"maps\big\level.pak"));
    assert!(move_back(&from, &to, None, &|| panic!("never forgotten"), &Progress::default()).is_err());
    assert!(is_junction(&from), "the old path is a junction again");
    assert_eq!(fs::read(from.join("game.exe")).unwrap().len(), 30_000, "and the game still finds its files");
    assert_eq!(stats(&to).unwrap(), (2, 100_000), "the moved copy is untouched");
    drop(lock);
    let (mbase, mother) = (scratch("big-back-fail-set"), scratch("big-back-fail-set-to"));
    let (mfrom, mto) = (mbase.join("models"), mother.join("models"));
    fill(&mfrom);
    let set = |_: &Path| Ok(());
    move_to(&mfrom, &mto, Some(&set), &|| Ok(()), &Progress::default()).unwrap();
    let lock = locked(&mto.join(r"maps\big\level.pak"));
    assert!(move_back(&mfrom, &mto, Some(&set), &|| panic!("never forgotten"), &Progress::default()).is_err());
    assert!(!mfrom.exists(), "the half copy it made is gone");
    assert_eq!(stats(&mto).unwrap(), (2, 100_000));
    drop(lock);
    for d in [base, other, mbase, mother] {
        let _ = fs::remove_dir_all(d);
    }
}

#[test]
fn c5_undoing_a_copy_keeps_files_it_did_not_make() {
    let base = scratch("big-made");
    let (dir, mine, theirs) = (base.join("d"), base.join(r"d\mine.bin"), base.join(r"d\theirs.bin"));
    fs::create_dir_all(&dir).unwrap();
    fs::write(&mine, b"1").unwrap();
    fs::write(&theirs, b"2").unwrap();
    remove_made(&[dir.clone(), mine.clone()]);
    assert!(!mine.exists() && theirs.exists() && dir.exists());
    let _ = fs::remove_dir_all(&base);
}

#[test]
fn c5_a_move_refuses_a_target_with_files_and_keeps_them() {
    let (base, other) = (scratch("big-to-busy"), scratch("big-to-busy-to"));
    let (from, to) = (base.join("Game"), other.join("Game"));
    fill(&from);
    fs::create_dir_all(&to).unwrap();
    fs::write(to.join("keep.txt"), b"mine").unwrap();
    assert!(move_to(&from, &to, None, &|| panic!("never recorded"), &Progress::default()).unwrap_err().contains("new or empty"));
    assert_eq!((fs::read(to.join("keep.txt")).unwrap(), stats(&from).unwrap()), (b"mine".to_vec(), (2, 100_000)));
    let _ = fs::remove_dir_all(&base);
    let _ = fs::remove_dir_all(&other);
}

#[test]
fn c5_files_that_arrive_during_a_copy_stop_the_switch_and_are_kept() {
    let (base, other) = (scratch("big-late"), scratch("big-late-to"));
    let (from, to) = (base.join("hub"), other.join("hub"));
    fill(&from);
    let setting = RefCell::new(PathBuf::from(&from));
    // A tool still writing to the folder being left, right as the setting switches away from it.
    let late = |when: &Path, into: &Path, p: &Path| {
        if p == when {
            let _ = fs::write(into.join("late.bin"), b"new");
        }
        *setting.borrow_mut() = p.to_path_buf();
        Ok(())
    };
    let late_at_from = |p: &Path| late(&to, &from, p);
    let err = move_to(&from, &to, Some(&late_at_from), &|| panic!("never recorded"), &Progress::default()).unwrap_err();
    assert!(err.contains("changed"), "{err}");
    assert_eq!((fs::read(from.join("late.bin")).unwrap(), stats(&from).unwrap()), (b"new".to_vec(), (3, 100_003)));
    assert_eq!((setting.borrow().clone(), to.exists()), (from.clone(), false), "the setting and the copy are undone");
    fs::remove_file(from.join("late.bin")).unwrap();
    let plain = |p: &Path| late(Path::new(""), &from, p);
    move_to(&from, &to, Some(&plain), &|| Ok(()), &Progress::default()).unwrap();
    let late_at_to = |p: &Path| late(&from, &to, p);
    assert!(move_back(&from, &to, Some(&late_at_to), &|| panic!("never forgotten"), &Progress::default()).unwrap_err().contains("changed"));
    assert_eq!((stats(&to).unwrap(), setting.borrow().clone(), from.exists()), ((3, 100_003), to.clone(), false));
    let _ = fs::remove_dir_all(&base);
    let _ = fs::remove_dir_all(&other);
}

#[test]
fn c5_a_folder_holding_a_link_is_refused_and_nothing_changes() {
    let (base, outside, other) = (scratch("big-link"), scratch("big-link-out"), scratch("big-link-to"));
    let from = base.join("Game");
    fill(&from);
    crate::storage::walk::tests::junction(&from.join("link"), &outside);
    let err = move_to(&from, &other.join("Game"), None, &|| panic!("never recorded"), &Progress::default()).unwrap_err();
    assert!(err.contains("link"), "{err}");
    assert!(!other.join("Game").exists() && from.join("game.exe").exists());
    let _ = fs::remove_dir(from.join("link"));
    let _ = fs::remove_dir_all(&base);
    let _ = fs::remove_dir_all(&other);
    let _ = fs::remove_dir_all(&outside);
}

#[test]
fn c5_a_failed_link_back_says_the_data_moved_and_names_move_back() {
    let (from, to) = (Path::new(r"C:\Games\X"), Path::new(r"D:\Games\X"));
    let said = link_failed(from, to, r"C:\Games\X: Access is denied. (os error 5)");
    assert!(said.contains(r"moved to D:\Games\X") && said.contains(r"link back at C:\Games\X could not be made"), "{said}");
    assert!(said.contains("Access is denied") && said.contains("Move back"), "{said}");
}
