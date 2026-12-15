//! Safety source: folder moves from `moves.json`, both known folders (Downloads and the rest) and
//! big folders (games, AI models). Undo is the same move back the Storage tab offers.

use super::{ok_or_message, Entry, Source};
use crate::storage::known::{self, Moves};
use serde_json::Value;
use std::path::Path;

pub const SOURCE: Source = Source { id: "move", list, undo };

fn name(id: &str, from: &str) -> String {
    match known::FOLDERS.iter().find(|(k, _)| *k == id) {
        Some((k, _)) => k[..1].to_uppercase() + &k[1..],
        None => Path::new(from).file_name().map_or_else(|| from.to_string(), |n| n.to_string_lossy().into_owned()),
    }
}

pub fn entries(moves: &Moves) -> Vec<Entry> {
    moves
        .iter()
        .map(|(id, m)| Entry::new("move", id, m.t.max(0) as u64, format!("Moved {}", name(id, &m.from)), format!("From {} to {}", m.from, m.to)).undo(false, false))
        .collect()
}

fn list() -> Vec<Entry> {
    entries(&known::load_moves())
}

fn undo(id: &str) -> Value {
    ok_or_message(if known::FOLDERS.iter().any(|(k, _)| *k == id) { known::move_back(id) } else { crate::storage::big::move_back_now(id) })
}
