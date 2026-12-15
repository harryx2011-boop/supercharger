//! Duplicate finder (plan Q90): same size, then the same BLAKE3 of the first 64 KiB, then the
//! same full BLAKE3. The oldest copy (ties: the shorter path, then A-Z) is the one to keep; the
//! UI pre-selects the others for the Recycle Bin.
// ponytail: hard links to one file show up as duplicates (recycling one frees nothing); add a
// file-id check when that matters.

use super::jobs::Progress;
use super::walk::walk;
use rayon::prelude::*;
use serde::Serialize;
use std::collections::HashMap;
use std::fs::File;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

const PARTIAL: u64 = 64 * 1024;

pub struct Candidate {
    pub path: PathBuf,
    pub bytes: u64,
    pub modified: i64,
}

#[derive(Serialize, Debug, Clone, PartialEq)]
pub struct DupFile {
    pub path: String,
    pub modified: i64,
}

#[derive(Serialize, Debug)]
pub struct Group {
    pub hash: String,
    pub bytes: u64,
    /// Oldest first.
    pub files: Vec<DupFile>,
    pub keep: String,
}

/// Orders copies oldest first (ties: shorter path, then A-Z); the first is the one to keep.
pub fn oldest_first(files: &mut [DupFile]) {
    files.sort_by(|a, b| (a.modified, a.path.len(), &a.path).cmp(&(b.modified, b.path.len(), &b.path)));
}

/// BLAKE3 of the whole file, or of its first `limit` bytes.
fn hash(path: &Path, limit: Option<u64>) -> Option<String> {
    let f = File::open(path).ok()?;
    let mut h = blake3::Hasher::new();
    match limit {
        Some(n) => h.update_reader(f.take(n)).ok()?,
        None => h.update_reader(f).ok()?,
    };
    Some(h.finalize().to_hex().to_string())
}

/// Splits same-size files by a hash; keeps only buckets with two or more files.
fn split(files: Vec<Candidate>, limit: Option<u64>, p: &Progress) -> Vec<(String, Vec<Candidate>)> {
    let hashed: Vec<(String, Candidate)> = files
        .into_par_iter()
        .filter_map(|c| {
            if p.cancelled() {
                return None;
            }
            p.at(&c.path);
            hash(&c.path, limit).map(|h| (h, c))
        })
        .collect();
    let mut by: HashMap<String, Vec<Candidate>> = HashMap::new();
    for (h, c) in hashed {
        by.entry(h).or_default().push(c);
    }
    by.into_iter().filter(|(_, v)| v.len() > 1).collect()
}

/// Groups candidates into duplicate sets, the sets that waste the most bytes first.
pub fn group(files: Vec<Candidate>, p: &Progress) -> Vec<Group> {
    let mut by_size: HashMap<u64, Vec<Candidate>> = HashMap::new();
    for c in files {
        by_size.entry(c.bytes).or_default().push(c);
    }
    let mut groups: Vec<Group> = Vec::new();
    for same in by_size.into_values().filter(|v| v.len() > 1) {
        let bytes = same[0].bytes;
        for (partial, part) in split(same, Some(PARTIAL), p) {
            // Up to 64 KiB the partial hash already covers the whole file.
            let full = if bytes <= PARTIAL { vec![(partial, part)] } else { split(part, None, p) };
            for (hash, set) in full {
                let mut files: Vec<DupFile> = set.into_iter().map(|c| DupFile { path: c.path.display().to_string(), modified: c.modified }).collect();
                oldest_first(&mut files);
                groups.push(Group { hash, bytes, keep: files[0].path.clone(), files });
            }
        }
    }
    groups.sort_by_key(|g| std::cmp::Reverse(g.bytes * (g.files.len() as u64 - 1)));
    groups
}

/// The duplicates job over every file of at least `min_bytes` under `root`.
pub fn dupes(root: &Path, min_bytes: u64, p: &Progress) -> Result<serde_json::Value, String> {
    let found = Mutex::new(Vec::new());
    let min = min_bytes.max(1);
    walk(root, 0, 0, p, &|path, bytes, modified| {
        if bytes >= min {
            found.lock().expect("candidates").push(Candidate { path: path.to_path_buf(), bytes, modified });
        }
    });
    let groups = group(found.into_inner().expect("candidates"), p);
    if p.cancelled() {
        return Err("cancelled".into());
    }
    Ok(serde_json::json!({ "groups": groups }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::storage::walk::tests::scratch;
    use std::fs;
    use std::time::{Duration, SystemTime};

    fn f(path: &str, modified: i64) -> DupFile {
        DupFile { path: path.into(), modified }
    }

    #[test]
    fn keep_is_the_oldest_then_the_shortest_path() {
        let mut v = vec![f(r"C:\b\x.bin", 30), f(r"C:\a\long\x.bin", 10), f(r"C:\z.bin", 10), f(r"C:\y.bin", 10)];
        oldest_first(&mut v);
        let order: Vec<&str> = v.iter().map(|d| d.path.as_str()).collect();
        assert_eq!(order, [r"C:\y.bin", r"C:\z.bin", r"C:\a\long\x.bin", r"C:\b\x.bin"]);
    }

    #[test]
    fn dupes_need_the_same_full_content_and_keep_the_oldest() {
        let root = scratch("dupes");
        fs::create_dir_all(root.join("sub")).unwrap();
        let mut big = vec![7u8; 100_000];
        for name in ["a.bin", "b.bin", r"sub\c.bin"] {
            fs::write(root.join(name), &big).unwrap();
        }
        *big.last_mut().unwrap() = 8; // same size and same first 64 KiB, different end
        fs::write(root.join("d.bin"), &big).unwrap();
        fs::write(root.join("e.bin"), vec![7u8; 5]).unwrap();
        fs::write(root.join("s1.txt"), b"same").unwrap();
        fs::write(root.join("s2.txt"), b"same").unwrap();
        let old = SystemTime::now() - Duration::from_secs(3600);
        fs::File::options().write(true).open(root.join("b.bin")).unwrap().set_modified(old).unwrap();

        let v = dupes(&root, 1, &Progress::default()).unwrap();
        let groups = v["groups"].as_array().unwrap();
        assert_eq!(groups.len(), 2, "{v:#}");
        let g = &groups[0];
        assert_eq!(g["bytes"], 100_000);
        assert_eq!(g["files"].as_array().unwrap().len(), 3);
        assert!(g["keep"].as_str().unwrap().ends_with("b.bin"));
        assert_eq!(g["files"][0]["path"], g["keep"]);
        assert_eq!(groups[1]["bytes"], 4);
        assert_eq!(dupes(&root, 10, &Progress::default()).unwrap()["groups"].as_array().unwrap().len(), 1, "min bytes drops the small pair");
        let _ = fs::remove_dir_all(&root);
    }
}
