//! The classifiers every caller of a bounded ONNX call (`OnnxCallGate`)
//! decides by: the error's variant, never its text.

use corpus_kit::encoder::EncoderError;

/// Whether `error` is a bound's overrun or a dead model: never transient and
/// never a refusal, whatever its text says.
pub fn is_dead_or_overrun(error: &EncoderError) -> bool {
    matches!(error, EncoderError::DeadlineExceeded(_) | EncoderError::ModelDead(_))
}

/// Whether a bounded ONNX call's caller passes `error` on unchanged rather
/// than mapping it to its own class. Swift also passes the caller's own task
/// cancellation; Rust has no task cancellation (a blocking caller cannot be
/// cancelled while it waits), so this is exactly `is_dead_or_overrun`.
pub fn passes_through(error: &EncoderError) -> bool {
    is_dead_or_overrun(error)
}

#[cfg(test)]
#[path = "dead_or_overrun_tests.rs"]
mod tests;
