//! optimizerDuck History files kept in memory; a refresh opens only new or changed files (spec S33).

use std::collections::BTreeMap;

/// One folder entry: file name, length in bytes, modified time in nanoseconds.
pub type Entry = (String, u64, u128);

#[derive(Default)]
pub struct FileCache {
    files: BTreeMap<String, (u64, u128, String)>,
}

impl FileCache {
    pub const fn new() -> Self {
        Self { files: BTreeMap::new() }
    }

    /// Brings the cache in line with `listing`; `read` is called only for new or changed files.
    /// Returns how many files were read.
    pub fn refresh(&mut self, listing: &[Entry], mut read: impl FnMut(&str) -> Option<String>) -> usize {
        self.files.retain(|name, _| listing.iter().any(|(n, _, _)| n == name));
        let mut n = 0;
        for (name, len, modified) in listing {
            if self.files.get(name).is_some_and(|(l, m, _)| l == len && m == modified) {
                continue;
            }
            n += 1;
            match read(name) {
                Some(text) => {
                    self.files.insert(name.clone(), (*len, *modified, text));
                }
                None => {
                    self.files.remove(name);
                }
            }
        }
        n
    }

    /// `(file name, text)` pairs for `od_sync::parse_all`.
    pub fn files(&self) -> Vec<(String, String)> {
        self.files.iter().map(|(n, (_, _, t))| (n.clone(), t.clone())).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn listing(n: usize) -> Vec<Entry> {
        (0..n).map(|i| (format!("{i}.json"), 100, 1)).collect()
    }

    #[test]
    fn s33_one_new_file_among_200_opens_only_that_file() {
        let mut c = FileCache::default();
        assert_eq!(c.refresh(&listing(200), |_| Some("x".into())), 200);
        let mut more = listing(200);
        more.push(("new.json".into(), 50, 2));
        let mut opened = Vec::new();
        assert_eq!(c.refresh(&more, |n| { opened.push(n.to_string()); Some("y".into()) }), 1);
        assert_eq!(opened, ["new.json"]);
        assert_eq!(c.files().len(), 201);
    }

    #[test]
    fn a_changed_file_is_read_again_and_a_deleted_one_dropped() {
        let mut c = FileCache::default();
        c.refresh(&[("a.json".into(), 10, 1), ("b.json".into(), 10, 1)], |_| Some("old".into()));
        let read = c.refresh(&[("a.json".into(), 12, 1)], |_| Some("new".into()));
        assert_eq!(read, 1);
        assert_eq!(c.files(), vec![("a.json".to_string(), "new".to_string())]);
    }

    #[test]
    fn an_unreadable_file_is_tried_again_next_time() {
        let mut c = FileCache::default();
        c.refresh(&[("a.json".into(), 10, 1)], |_| None);
        assert_eq!(c.refresh(&[("a.json".into(), 10, 1)], |_| Some("ok".into())), 1);
    }
}
