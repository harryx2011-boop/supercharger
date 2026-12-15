//! Parallel folder walk for the space map and duplicate finder (plan Q89). Junctions, symlinks
//! and other reparse points are skipped, so a walk never leaves the tree it was given or loops.
//! The tree keeps the largest `TOP_CHILDREN` folders per level down to `TREE_DEPTH`; deeper
//! folders still count in their parent's bytes.
// ponytail: OneDrive placeholders are reparse points too, so cloud-only files are not counted.

use super::jobs::Progress;
use rayon::prelude::*;
use serde::Serialize;
use std::fs;
use std::os::windows::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::sync::Mutex;
use std::time::UNIX_EPOCH;

const REPARSE: u32 = 0x400;
pub const TOP_CHILDREN: usize = 40;
pub const TREE_DEPTH: u32 = 6;
pub const BIG_FILES: usize = 100;

#[derive(Serialize, Debug, Default)]
pub struct Node {
    pub name: String,
    pub path: String,
    pub bytes: u64,
    pub children: Vec<Node>,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct BigFile {
    pub bytes: u64,
    pub path: String,
    /// Unix milliseconds.
    pub modified: i64,
}

pub fn unix_ms(m: &fs::Metadata) -> i64 {
    m.modified().ok().and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map_or(0, |d| d.as_millis() as i64)
}

/// Walks `dir` in parallel. `on_file(path, bytes, modified_ms)` sees every regular file.
pub fn walk(dir: &Path, depth: u32, keep_depth: u32, p: &Progress, on_file: &(dyn Fn(&Path, u64, i64) + Sync)) -> Node {
    let name = dir.file_name().map_or_else(|| dir.display().to_string(), |n| n.to_string_lossy().into_owned());
    let mut node = Node { name, path: dir.display().to_string(), ..Node::default() };
    if p.cancelled() {
        return node;
    }
    let Ok(rd) = fs::read_dir(dir) else { return node };
    let (mut files, mut subdirs) = (0u64, Vec::<PathBuf>::new());
    for e in rd.flatten() {
        // On Windows this is the entry's own metadata from the directory listing: no link is followed.
        let Ok(m) = e.metadata() else { continue };
        if m.file_attributes() & REPARSE != 0 {
            continue;
        }
        if m.is_dir() {
            subdirs.push(e.path());
        } else {
            files += 1;
            node.bytes += m.len();
            on_file(&e.path(), m.len(), unix_ms(&m));
        }
    }
    p.add(files, node.bytes);
    p.at(dir);
    let mut children: Vec<Node> = subdirs.par_iter().map(|d| walk(d, depth + 1, keep_depth, p, on_file)).collect();
    node.bytes += children.iter().map(|c| c.bytes).sum::<u64>();
    if depth < keep_depth {
        children.sort_by_key(|c| std::cmp::Reverse(c.bytes));
        children.truncate(TOP_CHILDREN);
        node.children = children;
    }
    node
}

/// Keeps the `n` largest files seen, with a cheap lock-free floor check first.
pub struct Biggest {
    n: usize,
    floor: AtomicU64,
    files: Mutex<Vec<BigFile>>,
}

impl Biggest {
    pub fn new(n: usize) -> Self {
        Self { n, floor: AtomicU64::new(0), files: Mutex::new(Vec::new()) }
    }

    pub fn offer(&self, path: &Path, bytes: u64, modified: i64) {
        if bytes == 0 || bytes < self.floor.load(Relaxed) {
            return;
        }
        let mut v = self.files.lock().expect("biggest");
        v.push(BigFile { bytes, path: path.display().to_string(), modified });
        if v.len() >= self.n * 2 {
            top(&mut v, self.n);
            if let Some(last) = v.last() {
                self.floor.store(last.bytes, Relaxed);
            }
        }
    }

    pub fn into_sorted(self) -> Vec<BigFile> {
        let mut v = self.files.into_inner().expect("biggest");
        top(&mut v, self.n);
        v
    }
}

fn top(v: &mut Vec<BigFile>, n: usize) {
    v.sort_by(|a, b| b.cmp(a));
    v.truncate(n);
}

/// The scan job: folder tree plus the largest files.
pub fn scan(root: &Path, p: &Progress) -> Result<serde_json::Value, String> {
    let big = Biggest::new(BIG_FILES);
    let tree = walk(root, 0, TREE_DEPTH, p, &|path, bytes, modified| big.offer(path, bytes, modified));
    if p.cancelled() {
        return Err("cancelled".into());
    }
    let big_files: Vec<_> = big.into_sorted().into_iter().map(|f| serde_json::json!({ "path": f.path, "bytes": f.bytes, "modified": f.modified })).collect();
    Ok(serde_json::json!({ "tree": tree, "bigFiles": big_files }))
}

/// Total bytes under `dir` (parallel, no tree kept).
pub fn size(dir: &Path) -> u64 {
    walk(dir, 0, 0, &Progress::default(), &|_, _, _| {}).bytes
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    pub fn scratch(tag: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("sc-st-{tag}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        d
    }

    pub fn junction(link: &Path, target: &Path) {
        let made = std::process::Command::new("cmd").args(["/c", "mklink", "/J"]).arg(link).arg(target).output().unwrap();
        assert!(made.status.success(), "mklink /J: {made:?}");
    }

    #[test]
    fn biggest_keeps_the_top_n_in_order() {
        let b = Biggest::new(3);
        for (i, n) in [5u64, 1, 9, 7, 3, 8, 0].iter().enumerate() {
            b.offer(Path::new(&format!("f{i}")), *n, 0);
        }
        let got: Vec<u64> = b.into_sorted().iter().map(|f| f.bytes).collect();
        assert_eq!(got, [9, 8, 7]);
    }

    #[test]
    fn scan_sums_folders_and_skips_junctions() {
        let root = scratch("scan");
        let outside = scratch("scan-outside");
        fs::write(outside.join("huge.bin"), vec![0u8; 50_000]).unwrap();
        fs::create_dir_all(root.join(r"a\b")).unwrap();
        fs::write(root.join("top.bin"), vec![0u8; 100]).unwrap();
        fs::write(root.join(r"a\one.bin"), vec![0u8; 1000]).unwrap();
        fs::write(root.join(r"a\b\two.bin"), vec![0u8; 2000]).unwrap();
        junction(&root.join("link"), &outside);

        let v = scan(&root, &Progress::default()).unwrap();
        assert_eq!(v["tree"]["bytes"], 3100, "junction target not counted");
        assert_eq!(v["tree"]["children"][0]["name"], "a");
        assert_eq!(v["tree"]["children"][0]["bytes"], 3000);
        assert_eq!(v["tree"]["children"][0]["children"][0]["bytes"], 2000);
        assert_eq!(v["bigFiles"][0]["bytes"], 2000);
        assert_eq!(v["bigFiles"].as_array().unwrap().len(), 3);
        assert_eq!(size(&root), 3100);
        let _ = fs::remove_dir_all(&root);
        let _ = fs::remove_dir_all(&outside);
    }
}
