//! Whether a fall-back is moving an `OnnxGraphSet` off the engine, and the
//! lookups waiting for it to end. A lookup waits at most its own bound: a
//! fall-back walk is one bounded load per list plus the CPU; an overrun ends
//! the walk.

use std::sync::mpsc::{channel, Receiver, Sender};

use crate::fall_back_woken::Woken;

/// The fall-back mark and the lookups waiting for it, kept under the set's
/// state lock.
#[derive(Default)]
pub struct FallBackWatch {
    moving: bool,
    waiters: Vec<Sender<Woken>>,
}

impl FallBackWatch {
    /// A fall-back starts moving the set.
    pub fn begin(&mut self) {
        self.moving = true;
    }

    /// Whether a fall-back is moving the set.
    pub fn moving(&self) -> bool {
        self.moving
    }

    /// A channel woken with `Woken::Moved` when the fall-back ends; the watch
    /// keeps a sender of its own for that.
    pub fn watch(&mut self) -> (Sender<Woken>, Receiver<Woken>) {
        let (sender, receiver) = channel();
        self.waiters.push(sender.clone());
        (sender, receiver)
    }

    /// The fall-back ended: every waiting lookup is woken.
    pub fn end(&mut self) {
        self.moving = false;
        for waiter in self.waiters.drain(..) {
            // A waiter whose bound already passed stopped listening; its send finds no receiver.
            let _ = waiter.send(Woken::Moved);
        }
    }
}

#[cfg(test)]
#[path = "fall_back_watch_tests.rs"]
mod tests;
