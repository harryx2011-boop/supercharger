//! Safety source: the Windows restore points Supercharger made before tweak batches. Listed so
//! Harry knows they exist; going back to one is Windows' System Restore, not an undo here.

use super::{Entry, Source};
use serde_json::json;
use supercharge_tweaks::undo::Store;

pub const SOURCE: Source = Source { id: "restore_point", list, undo: |_| json!({ "ok": false, "message": "open System Restore in Windows to go back to a restore point" }) };

pub fn entries(store: &Store) -> Vec<Entry> {
    store
        .batches()
        .into_iter()
        .filter_map(|b| {
            // The engine stores what Windows did ("created #7" or "skipped: <why>"); only a made one is a restore point.
            let name = b.restore_point.filter(|n| !n.starts_with("skipped"))?;
            Some(Entry::new("restore_point", &b.batch_id, b.t, format!("Restore point: {name}"), "Made before a tweak batch. Windows System Restore can take the PC back to it.".into()))
        })
        .collect()
}

fn list() -> Vec<Entry> {
    Store::reader().map(|s| entries(&s)).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_restore_point_windows_made_is_listed() {
        let dir = std::env::temp_dir().join(format!("sc-restore-point-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        // What the engine stores (`restore::describe`), and the bare name older batches stored.
        for (id, t, rp) in [("b1", 1, "created #7"), ("b2", 2, "skipped: System Protection is off"), ("b3", 3, "skipped: Windows already made one in the last 24 hours (#6)"), ("b4", 4, "Supercharger tweaks")] {
            let batch = format!(r#"{{"batchId":"{id}","t":{t},"on":["dark-mode"],"off":[],"restorePoint":"{rp}","records":[]}}"#);
            std::fs::write(dir.join(format!("{id}.json")), batch).unwrap();
        }
        let shown: Vec<String> = entries(&Store::at(dir.clone())).into_iter().map(|e| e.id).collect();
        let _ = std::fs::remove_dir_all(&dir);
        assert!(shown.iter().any(|id| id.ends_with("b1")) && shown.iter().any(|id| id.ends_with("b4")), "{shown:?}");
        assert_eq!(shown.len(), 2, "a skipped restore point was not made, so it is not listed: {shown:?}");
    }
}
