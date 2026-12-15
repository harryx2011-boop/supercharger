//! Undo log and dated batch history: one `b<unix-ns>.json` per batch under
//! `%ProgramData%\Supercharge\undo` (Admins write, Users read). A record names a tweak id and an
//! action index; the key it writes always comes from the catalog, and the recorded old value must
//! fit that action's kind and type, or that record (not the batch) is dropped.

use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::path::PathBuf;

use crate::catalog::Catalog;
use crate::{secure, val};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Record {
    pub id: String,
    pub action: usize,
    /// `Action::key()` at the time of writing; must still match the catalog.
    pub key: String,
    /// The value before this batch wrote it (`null` = the registry value was absent).
    pub old: Value,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Batch {
    pub batch_id: String,
    /// Unix seconds.
    pub t: u64,
    pub on: Vec<String>,
    pub off: Vec<String>,
    #[serde(default)]
    pub undo_all: bool,
    pub restore_point: Option<String>,
    #[serde(default)]
    pub restore_seq: Option<i64>,
    #[serde(default)]
    pub records: Vec<Record>,
}

/// The `tweaks_history` row.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Summary {
    pub batch_id: String,
    pub t: u64,
    pub on: Vec<String>,
    pub off: Vec<String>,
    pub undo_all: bool,
    pub restore_point: Option<String>,
}

pub fn valid_id(id: &str) -> bool {
    id.len() > 1 && id.starts_with('b') && id[1..].chars().all(|c| c.is_ascii_digit())
}

fn order(id: &str) -> u128 {
    id[1..].parse().unwrap_or(0)
}

pub struct Store {
    dir: PathBuf,
}

impl Store {
    /// A plain folder (tests).
    pub fn at(dir: PathBuf) -> Self {
        Self { dir }
    }

    /// The secured ProgramData folder, created or adopted (elevated CLI only).
    pub fn open() -> Result<Self, String> {
        Ok(Self { dir: secure::undo_dir()? })
    }

    /// The ProgramData folder for reading; may not exist yet.
    pub fn reader() -> Result<Self, String> {
        Ok(Self { dir: secure::undo_path()? })
    }

    fn file(&self, id: &str) -> PathBuf {
        self.dir.join(format!("{id}.json"))
    }

    pub fn exists(&self, id: &str) -> bool {
        self.file(id).exists()
    }

    /// Every readable batch, oldest first. Unreadable files are skipped.
    pub fn batches(&self) -> Vec<Batch> {
        let Ok(rd) = std::fs::read_dir(&self.dir) else { return vec![] };
        let mut out: Vec<Batch> = rd
            .filter_map(|e| e.ok()?.file_name().into_string().ok())
            .filter_map(|n| n.strip_suffix(".json").filter(|id| valid_id(id)).map(String::from))
            .filter_map(|id| serde_json::from_str::<Batch>(&std::fs::read_to_string(self.file(&id)).ok()?).ok().filter(|b| b.batch_id == id))
            .collect();
        out.sort_by_key(|b| order(&b.batch_id));
        out
    }

    pub fn save(&self, b: &Batch) -> Result<(), String> {
        if !valid_id(&b.batch_id) {
            return Err(format!("bad batch id {}", b.batch_id));
        }
        let body = serde_json::to_string_pretty(b).map_err(|e| e.to_string())?;
        // Written beside the batch and renamed over it, so a power cut leaves the old file or the new one, never half.
        let (file, tmp) = (self.file(&b.batch_id), self.dir.join(format!("{}.json.tmp", b.batch_id)));
        std::fs::write(&tmp, body).and_then(|()| std::fs::rename(&tmp, &file)).map_err(|e| {
            let _ = std::fs::remove_file(&tmp);
            format!("cannot write the undo log: {e}")
        })
    }

    pub fn remove(&self, id: &str) {
        if valid_id(id) {
            let _ = std::fs::remove_file(self.file(id));
        }
    }
}

/// A batch is usable only if every id is in the catalog and every record targets one of that
/// tweak's own actions with a value of the right kind and type.
pub fn validate(cat: &Catalog, b: &Batch) -> Result<(), String> {
    if !valid_id(&b.batch_id) {
        return Err(format!("bad batch id {}", b.batch_id));
    }
    if let Some(id) = b.on.iter().chain(&b.off).find(|id| cat.find(id).is_none()) {
        return Err(format!("batch {}: unknown tweak {id}", b.batch_id));
    }
    for r in &b.records {
        let bad = |why: &str| Err(format!("batch {}: record {}#{}: {why}", b.batch_id, r.id, r.action));
        let Some(t) = cat.find(&r.id) else { return bad("unknown tweak") };
        let Some(a) = t.actions.get(r.action) else { return bad("no such action") };
        if a.key() != r.key {
            return bad("key is not this tweak's own");
        }
        if let Err(e) = val::from_json(a, &r.old) {
            return bad(&e);
        }
    }
    Ok(())
}

/// The batch with its stale parts cut away: ids the catalog no longer has, and records whose key,
/// action or value no longer fit it. `None` only when the batch id itself is bad.
fn sanitized(cat: &Catalog, mut b: Batch) -> Option<Batch> {
    if !valid_id(&b.batch_id) {
        return None;
    }
    b.on.retain(|id| cat.find(id).is_some());
    b.off.retain(|id| cat.find(id).is_some());
    let fits = |r: &Record| cat.find(&r.id).and_then(|t| t.actions.get(r.action)).is_some_and(|a| a.key() == r.key && val::from_json(a, &r.old).is_ok());
    b.records.retain(fits);
    Some(b)
}

/// Batches Undo can use, oldest first. A change that went stale after a catalog update is dropped
/// from its batch; the rest of the batch stays.
pub fn valid_batches(cat: &Catalog, store: &Store) -> Vec<Batch> {
    store.batches().into_iter().filter_map(|b| sanitized(cat, b)).collect()
}

/// Newest first.
pub fn history(cat: &Catalog, store: &Store) -> Vec<Summary> {
    let mut v: Vec<Summary> = valid_batches(cat, store)
        .into_iter()
        .map(|b| Summary { batch_id: b.batch_id, t: b.t, on: b.on, off: b.off, undo_all: b.undo_all, restore_point: b.restore_point })
        .collect();
    v.reverse();
    v
}
