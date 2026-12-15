//! Junk catalog for the Storage tab (plan 2026-11-07-lively Q71). Ids are fixed here and every
//! path is resolved here, from Windows or the user's profile, never taken from a caller. The app
//! cleans the user-level ids itself; the elevated `clean-junk` cleans only the admin ids.
//!
//! Cleaning never follows a junction or symlink: a link inside a cleaned folder is removed as a
//! link, and folders go through `std::fs::remove_dir_all`, which does not traverse links.

use std::fs;
use std::os::windows::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

const REPARSE: u32 = 0x400;
const DIRECTORY: u32 = 0x10;

#[derive(Debug)]
pub struct Junk {
    pub id: &'static str,
    pub name: &'static str,
    pub needs_admin: bool,
    pub detail: &'static str,
    /// Only top-level files whose name starts with this (any case) are junk; `None`: everything inside each root.
    pub only: Option<&'static str>,
    /// The folders this id cleans, before the exists check in [`roots`].
    pub roots: fn() -> Vec<PathBuf>,
    /// Top-level entries changed more recently than this stay (a running installer may own them).
    min_age_h: u64,
}

pub const CATALOG: &[Junk] = &[
    Junk { id: "user_temp", name: "Your temp files", needs_admin: false, detail: "Your Temp folder. Files changed in the last 24 hours stay.", only: None, roots: user_temp_roots, min_age_h: 24 },
    Junk { id: "windows_temp", name: "Windows temp files", needs_admin: true, detail: r"C:\Windows\Temp. Files changed in the last 24 hours stay.", only: None, roots: windows_temp_roots, min_age_h: 24 },
    Junk { id: "update_cache", name: "Windows Update leftovers", needs_admin: true, detail: r"Downloaded update files in SoftwareDistribution\Download. Windows fetches them again if it still needs them.", only: None, roots: update_cache_roots, min_age_h: 0 },
    Junk { id: "shader_cache", name: "Shader caches", needs_admin: false, detail: "DirectX, NVIDIA and AMD shader caches. Games rebuild them; the first launch after a clean can stutter.", only: None, roots: shader_cache_roots, min_age_h: 0 },
    Junk { id: "browser_cache", name: "Browser caches", needs_admin: false, detail: "Chrome, Edge and Firefox cache folders. Sign-ins and history stay; files an open browser is using stay too.", only: None, roots: browser_cache_roots, min_age_h: 0 },
    Junk { id: "thumbnails", name: "Thumbnail cache", needs_admin: false, detail: "Explorer's saved picture and video previews. Explorer rebuilds them as you browse; the files it has open stay.", only: Some("thumbcache_"), roots: thumbnail_roots, min_age_h: 0 },
    Junk { id: "crash_dumps", name: "App crash dumps", needs_admin: false, detail: "Memory dumps apps left in your CrashDumps folder when they crashed. Only a developer chasing that crash needs them.", only: None, roots: crash_dump_roots, min_age_h: 0 },
    Junk { id: "system_dumps", name: "System crash reports", needs_admin: true, detail: "Blue-screen minidumps, live kernel reports (often from a graphics driver reset) and Windows Error Reporting files. Keep them while you still chase a crash.", only: None, roots: system_dump_roots, min_age_h: 0 },
    Junk { id: "recycle_bin", name: "Recycle Bin", needs_admin: false, detail: "Empties the Recycle Bin on every drive. Files in it are gone for good after this.", only: None, roots: Vec::new, min_age_h: 0 },
];

pub fn find(id: &str) -> Option<&'static Junk> {
    CATALOG.iter().find(|j| j.id == id)
}

/// `--ids a,b` for the elevated CLI: every id must be in the catalog and need admin.
pub fn parse_admin_ids(s: &str) -> Result<Vec<&'static Junk>, String> {
    let ids: Vec<&str> = s.split(',').map(str::trim).filter(|i| !i.is_empty()).collect();
    if ids.is_empty() {
        return Err("--ids needs at least one junk id".into());
    }
    ids.into_iter()
        .map(|id| match find(id) {
            Some(j) if j.needs_admin => Ok(j),
            Some(_) => Err(format!("{id} is cleaned by the app, not the elevated tool")),
            None => Err(format!("unknown junk id {id:?}")),
        })
        .collect()
}

/// The Windows folder from the kernel, not from `%SystemRoot%` (the environment is the caller's).
pub fn windows_dir() -> Option<PathBuf> {
    let mut buf = [0u16; 260];
    let n = unsafe { windows_sys::Win32::System::SystemInformation::GetSystemWindowsDirectoryW(buf.as_mut_ptr(), buf.len() as u32) } as usize;
    (n > 0 && n < buf.len()).then(|| PathBuf::from(String::from_utf16_lossy(&buf[..n])))
}

fn local_app_data() -> Option<PathBuf> {
    std::env::var_os("LOCALAPPDATA").map(PathBuf::from).filter(|p| p.is_absolute())
}

/// A temp root must be a folder named Temp or Tmp, so a `%TEMP%` pointed at a profile or a
/// drive root is refused instead of emptied.
fn temp_ok(p: &Path) -> bool {
    p.is_absolute() && p.file_name().and_then(|n| n.to_str()).is_some_and(|n| n.eq_ignore_ascii_case("temp") || n.eq_ignore_ascii_case("tmp"))
}

/// Chrome and Edge keep one cache per profile folder; Firefox one per profile under `Profiles`.
fn browser_roots(lad: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    for user_data in [lad.join(r"Google\Chrome\User Data"), lad.join(r"Microsoft\Edge\User Data")] {
        for profile in subdirs(&user_data) {
            for cache in [r"Cache\Cache_Data", "Code Cache", "GPUCache"] {
                out.push(profile.join(cache));
            }
        }
    }
    out.extend(subdirs(&lad.join(r"Mozilla\Firefox\Profiles")).into_iter().map(|p| p.join("cache2")));
    out
}

/// Real (non-link) subfolders of `dir`.
fn subdirs(dir: &Path) -> Vec<PathBuf> {
    let Ok(rd) = fs::read_dir(dir) else { return Vec::new() };
    rd.flatten()
        .filter(|e| e.metadata().is_ok_and(|m| m.file_attributes() & (REPARSE | DIRECTORY) == DIRECTORY))
        .map(|e| e.path())
        .collect()
}

fn in_windows(subs: &[&str]) -> Vec<PathBuf> {
    windows_dir().map(|w| subs.iter().map(|s| w.join(s)).collect()).unwrap_or_default()
}

fn in_local(subs: &[&str]) -> Vec<PathBuf> {
    local_app_data().map(|l| subs.iter().map(|s| l.join(s)).collect()).unwrap_or_default()
}

fn user_temp_roots() -> Vec<PathBuf> {
    vec![std::env::temp_dir()].into_iter().filter(|p| temp_ok(p)).collect()
}

fn windows_temp_roots() -> Vec<PathBuf> {
    in_windows(&["Temp"])
}

fn update_cache_roots() -> Vec<PathBuf> {
    in_windows(&[r"SoftwareDistribution\Download"])
}

fn shader_cache_roots() -> Vec<PathBuf> {
    in_local(&[r"D3DSCache", r"NVIDIA\DXCache", r"NVIDIA\GLCache", r"AMD\DxCache", r"AMD\GLCache"])
}

fn browser_cache_roots() -> Vec<PathBuf> {
    local_app_data().map(|l| browser_roots(&l)).unwrap_or_default()
}

fn thumbnail_roots() -> Vec<PathBuf> {
    in_local(&[r"Microsoft\Windows\Explorer"])
}

fn crash_dump_roots() -> Vec<PathBuf> {
    in_local(&["CrashDumps"])
}

fn system_dump_roots() -> Vec<PathBuf> {
    let wer = supercharge_tweaks::program_data().map(|p| p.join(r"Microsoft\Windows\WER")).map(|w| vec![w.join("ReportArchive"), w.join("ReportQueue")]).unwrap_or_default();
    in_windows(&["Minidump", "LiveKernelReports"]).into_iter().chain(wer).collect()
}

/// The folders whose contents a junk id cleans that exist now; empty for the Recycle Bin (the shell owns it).
pub fn roots(j: &Junk) -> Vec<PathBuf> {
    (j.roots)().into_iter().filter(|p| p.is_dir()).collect()
}

/// Top-level files (never folders or links) in `root` whose name starts with `prefix`, any case, with their sizes.
fn prefixed_files(root: &Path, prefix: &str) -> Vec<(PathBuf, u64)> {
    let Ok(rd) = fs::read_dir(root) else { return Vec::new() };
    let prefix = prefix.to_lowercase();
    rd.flatten()
        .filter(|e| e.file_name().to_string_lossy().to_lowercase().starts_with(&prefix))
        .filter_map(|e| e.metadata().ok().filter(|m| m.file_attributes() & (REPARSE | DIRECTORY) == 0).map(|m| (e.path(), m.len())))
        .collect()
}

fn files_size(root: &Path, prefix: &str) -> u64 {
    prefixed_files(root, prefix).iter().map(|(_, n)| n).sum()
}

/// Deletes the matching files; a file another process holds open stays silently.
fn clean_files(root: &Path, prefix: &str) -> u64 {
    prefixed_files(root, prefix).into_iter().filter(|(p, _)| fs::remove_file(p).is_ok()).map(|(_, n)| n).sum()
}

/// Bytes one root of a junk id holds; whole folders are sized with `folder` (the app passes its parallel walk).
pub fn root_bytes(root: &Path, only: Option<&str>, folder: &dyn Fn(&Path) -> u64) -> u64 {
    match only {
        Some(prefix) => files_size(root, prefix),
        None => folder(root),
    }
}

/// Bytes under `dir`, not following links.
pub fn dir_size(dir: &Path) -> u64 {
    let Ok(rd) = fs::read_dir(dir) else { return 0 };
    rd.flatten()
        .filter_map(|e| e.metadata().ok().map(|m| (e.path(), m)))
        .map(|(p, m)| match (m.file_attributes() & REPARSE != 0, m.is_dir()) {
            (true, _) => 0,
            (false, true) => dir_size(&p),
            (false, false) => m.len(),
        })
        .sum()
}

/// Whether anything under `dir` (not following links) changed after `cutoff`. A folder's own date
/// moves only when its direct entries change, so a fresh file deep inside an old folder is found here.
fn has_newer(dir: &Path, cutoff: SystemTime) -> bool {
    let Ok(rd) = fs::read_dir(dir) else { return true };
    rd.flatten().any(|e| {
        let Ok(m) = e.metadata() else { return true };
        m.modified().map_or(true, |t| t > cutoff) || (m.file_attributes() & (REPARSE | DIRECTORY) == DIRECTORY && has_newer(&e.path(), cutoff))
    })
}

/// Deletes what is inside `root` (not `root` itself) and returns the bytes freed. Entries
/// changed within `min_age_h` hours stay, and so does a folder holding any such file; locked
/// files stay silently.
pub fn clean_root(root: &Path, min_age_h: u64) -> u64 {
    let before = dir_size(root);
    let cutoff = SystemTime::now().checked_sub(Duration::from_secs(min_age_h * 3600)).unwrap_or(SystemTime::UNIX_EPOCH);
    let Ok(rd) = fs::read_dir(root) else { return 0 };
    for e in rd.flatten() {
        // `DirEntry::metadata` describes the entry itself on Windows: a link is not followed.
        let Ok(m) = e.metadata() else { continue };
        let (p, attrs) = (e.path(), m.file_attributes());
        if min_age_h > 0 && (m.modified().map_or(true, |t| t > cutoff) || (attrs & (REPARSE | DIRECTORY) == DIRECTORY && has_newer(&p, cutoff))) {
            continue;
        }
        let _ = match (attrs & REPARSE != 0, attrs & DIRECTORY != 0) {
            (true, true) => fs::remove_dir(&p), // the junction or link only
            (false, true) => fs::remove_dir_all(&p),
            (_, false) => fs::remove_file(&p),
        };
    }
    before.saturating_sub(dir_size(root))
}

/// Total bytes a folder-backed junk id holds now.
pub fn size(j: &Junk) -> u64 {
    roots(j).iter().map(|r| root_bytes(r, j.only, &dir_size)).sum()
}

/// Cleans every root of a folder-backed junk id; returns the bytes freed.
pub fn clean(j: &Junk) -> u64 {
    roots(j)
        .iter()
        .map(|r| match j.only {
            Some(prefix) => clean_files(r, prefix),
            None => clean_root(r, j.min_age_h),
        })
        .sum()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs::File;

    fn scratch(tag: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("sc-junk-{tag}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn admin_ids_come_only_from_the_catalog() {
        let ids: Vec<_> = parse_admin_ids("windows_temp, update_cache").unwrap().iter().map(|j| j.id).collect();
        assert_eq!(ids, ["windows_temp", "update_cache"]);
        assert!(parse_admin_ids("user_temp").unwrap_err().contains("app"));
        assert!(parse_admin_ids(r"..\..\Windows").unwrap_err().contains("unknown"));
        assert!(parse_admin_ids("").is_err() && parse_admin_ids(" , ").is_err());
        let mut names: Vec<_> = CATALOG.iter().map(|j| j.id).collect();
        names.sort();
        names.dedup();
        assert_eq!(names.len(), CATALOG.len());
    }

    #[test]
    fn temp_roots_must_be_named_temp() {
        assert!(temp_ok(Path::new(r"C:\Users\h\AppData\Local\Temp")) && temp_ok(Path::new(r"D:\tmp")));
        assert!(!temp_ok(Path::new(r"C:\")) && !temp_ok(Path::new(r"C:\Users\h")) && !temp_ok(Path::new("Temp")));
        assert!(windows_dir().is_some_and(|w| w.join("System32").is_dir()));
    }

    #[test]
    fn clean_keeps_recent_files_and_never_follows_a_junction() {
        let root = scratch("root");
        let outside = scratch("outside");
        fs::write(outside.join("keep.txt"), b"precious").unwrap();
        let old = SystemTime::now() - Duration::from_secs(48 * 3600);
        fs::write(root.join("old.bin"), vec![1u8; 4096]).unwrap();
        File::options().write(true).open(root.join("old.bin")).unwrap().set_modified(old).unwrap();
        fs::write(root.join("new.bin"), vec![1u8; 100]).unwrap();
        fs::create_dir_all(root.join(r"dir\deep")).unwrap();
        fs::write(root.join(r"dir\deep\f.bin"), vec![2u8; 1000]).unwrap();
        let link = root.join("link");
        let made = std::process::Command::new("cmd").args(["/c", "mklink", "/J"]).arg(&link).arg(&outside).output().unwrap();
        assert!(made.status.success(), "mklink /J failed: {made:?}");

        let freed_old = clean_root(&root, 24);
        assert!(root.join("new.bin").exists(), "a file changed today must stay");
        assert!(!root.join("old.bin").exists(), "a two-day-old file goes");
        assert!(freed_old >= 4096, "freed {freed_old}");

        let freed = clean_root(&root, 0);
        assert!(freed >= 1100, "freed {freed}");
        assert_eq!(fs::read_dir(&root).unwrap().count(), 0, "root emptied, junction removed as a link");
        assert_eq!(fs::read(outside.join("keep.txt")).unwrap(), b"precious", "junction target untouched");
        let _ = fs::remove_dir_all(&root);
        let _ = fs::remove_dir_all(&outside);
    }

    fn age_dir(dir: &Path, t: SystemTime) {
        use std::os::windows::fs::OpenOptionsExt;
        File::options().access_mode(0x100).custom_flags(0x0200_0000).open(dir).unwrap().set_modified(t).unwrap();
    }

    #[test]
    fn an_old_folder_with_a_fresh_nested_file_stays() {
        let root = scratch("nested");
        let old = SystemTime::now() - Duration::from_secs(48 * 3600);
        fs::create_dir_all(root.join(r"live\inner")).unwrap();
        fs::write(root.join(r"live\inner\new.txt"), b"in use").unwrap();
        age_dir(&root.join("live"), old);
        fs::create_dir_all(root.join(r"stale\inner")).unwrap();
        fs::write(root.join(r"stale\inner\old.txt"), b"left over").unwrap();
        File::options().write(true).open(root.join(r"stale\inner\old.txt")).unwrap().set_modified(old).unwrap();
        age_dir(&root.join(r"stale\inner"), old);
        age_dir(&root.join("stale"), old);

        clean_root(&root, 24);
        assert!(root.join(r"live\inner\new.txt").exists(), "a file changed today stays, however deep");
        assert!(!root.join("stale").exists(), "a folder with nothing new in it goes");
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn thumbnail_clean_takes_only_thumbcache_files() {
        let root = scratch("thumbs");
        fs::write(root.join("thumbcache_256.db"), vec![1u8; 2048]).unwrap();
        fs::write(root.join("ThumbCache_idx.db"), vec![1u8; 100]).unwrap();
        fs::write(root.join("iconcache_32.db"), vec![1u8; 500]).unwrap();
        fs::create_dir_all(root.join("thumbcache_dir")).unwrap();
        fs::write(root.join(r"thumbcache_dir\inner.db"), vec![1u8; 64]).unwrap();

        assert_eq!(files_size(&root, "thumbcache_"), 2148, "top-level files with the prefix, any case");
        assert_eq!(clean_files(&root, "thumbcache_"), 2148);
        assert!(!root.join("thumbcache_256.db").exists() && !root.join("ThumbCache_idx.db").exists());
        assert!(root.join("iconcache_32.db").exists(), "other caches stay");
        assert!(root.join(r"thumbcache_dir\inner.db").exists(), "folders are never taken by a file filter");
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn root_bytes_uses_the_folder_sizer_only_for_whole_folders() {
        let root = scratch("rootbytes");
        fs::write(root.join("thumbcache_1.db"), vec![1u8; 300]).unwrap();
        fs::write(root.join("other.db"), vec![1u8; 700]).unwrap();
        assert_eq!(root_bytes(&root, Some("thumbcache_"), &|_| 999_999), 300);
        assert_eq!(root_bytes(&root, None, &|_| 42), 42);
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn dump_and_thumbnail_ids_split_by_admin() {
        assert_eq!(parse_admin_ids("system_dumps").unwrap()[0].id, "system_dumps");
        assert!(parse_admin_ids("crash_dumps").unwrap_err().contains("app"));
        assert!(parse_admin_ids("thumbnails").unwrap_err().contains("app"));
        assert_eq!(find("thumbnails").unwrap().only, Some("thumbcache_"));
        let w = windows_dir().unwrap();
        let pd = supercharge_tweaks::program_data().unwrap();
        for r in (find("system_dumps").unwrap().roots)() {
            assert!(r.starts_with(&w) || r.starts_with(pd.join(r"Microsoft\Windows\WER")), "{r:?} is outside the dump folders");
        }
    }

    #[test]
    fn live_junk_sizes_print() {
        for j in CATALOG.iter().filter(|j| j.id != "recycle_bin") {
            println!("{:14} {:>8} MB  roots {}", j.id, size(j) >> 20, roots(j).len());
        }
    }
}
