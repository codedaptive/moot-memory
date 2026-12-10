//! The body of a bounded ONNX call (`OnnxCallGate`): one bound names it, so
//! the gate's calls and the session creation it runs share one spelling.

use corpus_kit::encoder::EncoderError;

/// The body of a bounded call, run once on its helper thread.
pub trait CallOp<T>: FnOnce() -> Result<T, EncoderError> + Send + 'static {}
impl<T, F: FnOnce() -> Result<T, EncoderError> + Send + 'static> CallOp<T> for F {}
