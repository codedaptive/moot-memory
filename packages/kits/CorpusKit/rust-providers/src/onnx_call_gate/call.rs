//! The gate's bounded wait: `call` runs one ONNX call on a helper thread and
//! `settle` turns its `Outcome` into the call's result.

use std::sync::mpsc;
use std::thread;
use std::time::Duration;

use corpus_kit::encoder::EncoderError;

use crate::call_op::CallOp;
use crate::onnx_call_bounds::OnnxCallBounds;

/// How one bounded wait ended.
pub(super) enum Outcome<T> {
    Answered(Result<T, EncoderError>),
    Overran,
}

/// Runs `op` on a new helper thread and waits for the first of its answer and
/// `bound`. `Err` only when the thread cannot be spawned.
pub(super) fn call<T: Send + 'static>(name: &str, step: &str, bound: Duration, bounds: &OnnxCallBounds,
                           op: impl CallOp<T>) -> Result<Outcome<T>, EncoderError> {
    let (sender, receiver) = mpsc::channel();
    let answer = sender.clone();
    // The handle is dropped: a stuck ONNX call can be neither cancelled nor
    // joined, so nothing ever waits on this thread.
    thread::Builder::new()
        .name("onnx-call".into())
        .spawn(move || {
            // After an overrun the caller has stopped listening; the late answer is dropped.
            let _ = answer.send(Outcome::Answered(op()));
        })
        .map_err(|error| EncoderError::InferenceFailed(format!("{name}: {step}: {error}")))?;
    Ok(bounds.first(bound, sender, receiver, Outcome::Overran)
        .unwrap_or_else(|| Outcome::Answered(Err(EncoderError::InferenceFailed(format!("{name}: {step} panicked"))))))
}

/// The answer, or for an overrun: `overran` called with its cause, then
/// `DeadlineExceeded` naming `name` (the model, or a first load's asset).
pub(super) fn settle<T>(name: &str, step: &str, bound: Duration, outcome: Outcome<T>,
             overran: impl FnOnce(String)) -> Result<T, EncoderError> {
    match outcome {
        Outcome::Answered(result) => result,
        Outcome::Overran => {
            let cause = format!("{step} did not return within {}", OnnxCallBounds::describe(bound));
            let error = EncoderError::DeadlineExceeded(format!("{name}: {cause}"));
            overran(cause);
            Err(error)
        }
    }
}
