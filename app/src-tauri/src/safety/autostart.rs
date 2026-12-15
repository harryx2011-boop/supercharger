//! Safety source: "Start with Windows" (HKCU Run). On by default, so it is listed with an Undo
//! that turns it off.

use super::{ok_or_message, Entry, Source};
use crate::notify::autostart;
use serde_json::Value;

pub const SOURCE: Source = Source { id: "autostart", list, undo };

fn list() -> Vec<Entry> {
    let Some(t) = autostart::since() else { return vec![] };
    let on = autostart::get();
    vec![Entry::new("autostart", "run", t, "Start with Windows".into(), "Supercharger starts in the tray when you sign in, so alerts and the weekly checkup can run".into()).undo(false, !on)]
}

fn undo(_: &str) -> Value {
    ok_or_message(autostart::set(false))
}
