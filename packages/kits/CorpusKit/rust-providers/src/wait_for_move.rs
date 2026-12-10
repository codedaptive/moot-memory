//! A lookup's bounded wait for a fall-back (`FallBackWatch`) to end.

use std::sync::mpsc::{Receiver, Sender};
use std::time::Duration;

use corpus_kit::encoder::EncoderError;

use crate::fall_back_woken::Woken;
use crate::onnx_call_bounds::OnnxCallBounds;

/// Wait on `channel` (from `FallBackWatch::watch`) for the fall-back to end,
/// for at most `remaining` of the lookup's `bound`. `Ok` when it ended (or
/// every sender is gone); once the time has passed,
/// `DeadlineExceeded("<model>: <step> did not return within <bound>")`, the
/// full bound in the text. It marks nothing: no ONNX call of this caller is
/// stuck.
pub fn wait_for_move(bounds: &OnnxCallBounds, bound: Duration, remaining: Duration, model: &str, step: &str,
                     (sender, receiver): (Sender<Woken>, Receiver<Woken>)) -> Result<(), EncoderError> {
    match bounds.first(remaining, sender, receiver, Woken::Overran) {
        Some(Woken::Overran) => Err(EncoderError::DeadlineExceeded(
            format!("{model}: {step} did not return within {}", OnnxCallBounds::describe(bound)))),
        Some(Woken::Moved) | None => Ok(()),
    }
}
