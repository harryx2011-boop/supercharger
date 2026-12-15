//! Safety source: tweak batches from the undo log. Undo applies the batch in reverse (what it
//! turned on goes off, what it turned off goes back on) through the same elevated
//! `apply-tweaks` path the Tweaks tab uses; ids come from the validated batch, never the UI.

use super::{Entry, Source};
use serde_json::{json, Value};
use supercharge_tweaks::catalog::Catalog;
use supercharge_tweaks::undo::{self, Batch, Store};

const TIMEOUT_MS: u32 = 300_000;

pub const SOURCE: Source = Source { id: "tweaks", list, undo: undo_batch };

fn names(cat: &Catalog, ids: &[String]) -> String {
    ids.iter().map(|id| cat.find(id).map_or(id.as_str(), |t| t.name.as_str())).collect::<Vec<_>>().join(", ")
}

/// True once a later batch undid everything or reversed every id of this one.
fn reversed(b: &Batch, later: &[Batch]) -> bool {
    let off_later = |id: &String| later.iter().any(|l| l.off.contains(id));
    let on_later = |id: &String| later.iter().any(|l| l.on.contains(id));
    later.iter().any(|l| l.undo_all) || (b.on.iter().all(off_later) && b.off.iter().all(on_later))
}

pub fn entries(cat: &Catalog, store: &Store) -> Vec<Entry> {
    let batches = undo::valid_batches(cat, store);
    batches
        .iter()
        .enumerate()
        .map(|(i, b)| {
            if b.undo_all {
                return Entry::new("tweaks", &b.batch_id, b.t, "Undid every tweak".into(), "Put back the settings Windows had before Supercharger's tweaks".into());
            }
            let mut parts = vec![];
            if !b.on.is_empty() {
                parts.push(format!("Turned on: {}", names(cat, &b.on)));
            }
            if !b.off.is_empty() {
                parts.push(format!("Turned off: {}", names(cat, &b.off)));
            }
            let title = format!("Tweaks: {} changed", b.on.len() + b.off.len());
            Entry::new("tweaks", &b.batch_id, b.t, title, parts.join(". ")).undo(true, reversed(b, &batches[i + 1..]))
        })
        .collect()
}

fn list() -> Vec<Entry> {
    Store::reader().map(|s| entries(supercharge_tweaks::catalog::load(), &s)).unwrap_or_default()
}

fn undo_batch(key: &str) -> Value {
    let cat = supercharge_tweaks::catalog::load();
    let Ok(store) = Store::reader() else { return json!({ "ok": false, "message": "the tweak log is not readable" }) };
    let Some(b) = undo::valid_batches(cat, &store).into_iter().find(|b| b.batch_id == key && !b.undo_all) else {
        return json!({ "ok": false, "message": "that tweak batch is not in the log" });
    };
    let args = vec!["apply-tweaks".into(), "--on".into(), b.off.join(","), "--off".into(), b.on.join(",")];
    let mut v = crate::apply::run_cli_elevated(args, TIMEOUT_MS).unwrap_or_else(|m| json!({ "ok": false, "message": m }));
    json!({ "ok": v["ok"] == true, "message": v["message"].take(), "needsAdmin": true })
}
