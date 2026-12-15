//! The rule behind `ai_sign_in` and `ai_sign_in_cancel`: one browser sign-in per provider at a
//! time, and a cancel that reaches only the sign-in that is waiting right now. Each sign-in owns a
//! fresh `Slot`, so a cancel sent when nothing waits finds no slot and leaves no signal behind for
//! a later sign-in. The slot is cleared by the sign-in itself, after its work (and so its
//! listener) is dropped; `cancel` returns only then, so the port and the flag are free on return.

use futures_util::future::{select, Either};
use std::future::Future;
use std::pin::pin;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;
use tokio::sync::Notify;

pub const ALREADY_OPEN: &str = "A sign-in is already open in your browser. Finish it there.";
pub const CANCELLED: &str = "Sign-in cancelled.";
const CANCEL_GRACE: Duration = Duration::from_secs(2);

#[derive(Default)]
struct Slot {
    cancel: Notify,
    done: Notify,
}

type Cell = Mutex<Option<Arc<Slot>>>;

fn held(c: &Cell) -> MutexGuard<'_, Option<Arc<Slot>>> {
    c.lock().unwrap_or_else(|p| p.into_inner())
}

/// Frees the provider's cell however the sign-in ends, then wakes a cancel that is waiting for it.
struct Release<'a>(&'a Cell, Arc<Slot>);

impl Drop for Release<'_> {
    fn drop(&mut self) {
        *held(self.0) = None;
        self.1.done.notify_waiters();
    }
}

pub struct SignIns {
    cells: [Cell; 2],
}

impl Default for SignIns {
    fn default() -> Self {
        Self::new()
    }
}

impl SignIns {
    pub const fn new() -> Self {
        Self { cells: [Mutex::new(None), Mutex::new(None)] }
    }

    #[cfg(test)]
    pub fn busy(&self, i: usize) -> bool {
        held(&self.cells[i]).is_some()
    }

    /// Runs `work` as provider `i`'s one sign-in. Refused while another is open; ends with
    /// `CANCELLED` (dropping `work`) when `cancel` is called for `i`.
    pub async fn run<F: Future<Output = Result<(), String>>>(&self, i: usize, work: F) -> Result<(), String> {
        let slot = Arc::new(Slot::default());
        {
            let mut cell = held(&self.cells[i]);
            if cell.is_some() {
                return Err(ALREADY_OPEN.into());
            }
            *cell = Some(slot.clone());
        }
        let _release = Release(&self.cells[i], slot.clone());
        let work = pin!(work);
        let cancelled = pin!(slot.cancel.notified());
        match select(work, cancelled).await {
            Either::Left((r, _)) => r,
            Either::Right(_) => Err(CANCELLED.into()),
        }
    }

    /// Stops provider `i`'s waiting sign-in and returns once it has let go; `false` when none waits.
    pub async fn cancel(&self, i: usize) -> bool {
        let Some(slot) = held(&self.cells[i]).clone() else { return false };
        let mut done = pin!(slot.done.notified());
        done.as_mut().enable();
        if !held(&self.cells[i]).as_ref().is_some_and(|s| Arc::ptr_eq(s, &slot)) {
            return false;
        }
        slot.cancel.notify_one();
        let _ = tokio::time::timeout(CANCEL_GRACE, done).await;
        true
    }
}

#[cfg(test)]
#[path = "tests/signin.rs"]
mod tests;
