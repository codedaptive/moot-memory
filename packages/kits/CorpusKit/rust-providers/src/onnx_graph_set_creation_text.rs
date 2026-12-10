//! How `OnnxGraphSet` splits a bounded session creation's result.

use corpus_kit::encoder::EncoderError;
use ort::session::Session;

use crate::dead_or_overrun::passes_through;

/// A bounded session creation's result: the session, or ONNX Runtime's error
/// text (`LoadFailed`, or a helper thread that failed) for the caller to
/// class; an error that passes through (`passes_through`: an overrun, a dead
/// set) is the outer `Err`, unchanged.
pub(super) fn creation_text(result: Result<Session, EncoderError>) -> Result<Result<Session, String>, EncoderError> {
    match result {
        Ok(session) => Ok(Ok(session)),
        Err(error) if passes_through(&error) => Err(error),
        Err(EncoderError::LoadFailed(text)) => Ok(Err(text)),
        Err(other) => Ok(Err(other.to_string())),
    }
}
