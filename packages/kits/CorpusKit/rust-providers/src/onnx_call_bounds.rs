//! How long an ONNX Runtime call may take before its caller stops waiting
//! (`OnnxCallGate`), and how the caller waits. The live bounds are far above
//! any load or run the encoders need: they exist only to end a call that
//! never returns (the likely cause of a daemon wedge after GPU out-of-memory
//! errors, S-617).

use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender};
#[cfg(any(test, feature = "test-seams"))]
use std::sync::Arc;
use std::time::Duration;

/// The bounds of one model's ONNX calls and the timer that waits them out.
/// Tests pass their own value; nothing reads a process-wide one.
#[derive(Clone)]
pub struct OnnxCallBounds {
    /// One unit attempt of a first load, an engine re-attempt or a fall-back.
    pub load: Duration,
    /// Creating a shape's session the first time it is used.
    pub lookup: Duration,
    /// One `session.run`.
    pub run: Duration,
    timer: Timer,
}

/// How the caller waits out a bound.
#[derive(Clone)]
enum Timer {
    /// `Receiver::recv_timeout`: no timer thread, so a call that finishes in
    /// time leaves nothing behind.
    Live,
    /// The tests' timer: it returns when the test lets the bound pass.
    /// Compiled only for tests and the `test-seams` feature.
    #[cfg(any(test, feature = "test-seams"))]
    Fake(Arc<dyn Fn(Duration) + Send + Sync>),
}

impl OnnxCallBounds {
    /// A load attempt creates the probe shape's session, which on Core ML
    /// compiles the graph; the measured loads take seconds, so three minutes
    /// is spent only by a load that is not coming back.
    pub const LIVE_LOAD: Duration = Duration::from_secs(180);
    /// A shape's first session reuses the compile cache and the shared
    /// weights the load already read; it takes well under a second, so 30
    /// seconds means it is stuck.
    pub const LIVE_LOOKUP: Duration = Duration::from_secs(30);
    /// The largest planned batch runs in well under a second; 30 seconds
    /// means the run is stuck, not slow.
    pub const LIVE_RUN: Duration = Duration::from_secs(30);

    /// The product's bounds, waited out by `recv_timeout`.
    pub fn live() -> Self {
        Self { load: Self::LIVE_LOAD, lookup: Self::LIVE_LOOKUP, run: Self::LIVE_RUN, timer: Timer::Live }
    }

    /// Bounds whose timer is `fake`: each bounded call runs `fake(bound)` on
    /// its own thread and counts the bound passed when it returns. A test
    /// seam: compiled only for tests and the `test-seams` feature.
    #[cfg(any(test, feature = "test-seams"))]
    pub fn with_fake_timer(load: Duration, lookup: Duration, run: Duration,
                           fake: Arc<dyn Fn(Duration) + Send + Sync>) -> Self {
        Self { load, lookup, run, timer: Timer::Fake(fake) }
    }

    /// `bound` as the error texts print it: "30.0 seconds", the text Swift's
    /// `Duration` prints.
    pub(crate) fn describe(bound: Duration) -> String {
        format!("{:?} seconds", bound.as_secs_f64())
    }

    /// The first message on `receiver`, or `overran` once `bound` has passed;
    /// `None` when the live timer sees every other sender gone with no message
    /// (the call panicked). `sender` is the caller's own end: the live timer
    /// drops it so a panicked call is seen at once; the fake one sends
    /// `overran` on it, so a panicked call there still gets `overran`.
    pub(crate) fn first<M: Send + 'static>(&self, bound: Duration, sender: Sender<M>, receiver: Receiver<M>,
                                           overran: M) -> Option<M> {
        match &self.timer {
            Timer::Live => {
                drop(sender);
                match receiver.recv_timeout(bound) {
                    Ok(message) => Some(message),
                    Err(RecvTimeoutError::Timeout) => Some(overran),
                    Err(RecvTimeoutError::Disconnected) => None,
                }
            }
            #[cfg(any(test, feature = "test-seams"))]
            Timer::Fake(fake) => {
                let fake = Arc::clone(fake);
                // Detached: the test ends the fake's wait itself; a send after
                // the caller took the call's answer finds no receiver and is dropped.
                std::thread::spawn(move || {
                    fake(bound);
                    let _ = sender.send(overran);
                });
                receiver.recv().ok()
            }
        }
    }
}

#[cfg(test)]
#[path = "onnx_call_bounds_tests.rs"]
mod tests;
