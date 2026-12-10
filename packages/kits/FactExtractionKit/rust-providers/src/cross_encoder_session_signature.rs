//! The one graph signature the cross-encoder judge's ONNX model may have,
//! checked on the session's declared inputs and outputs when it loads
//! (`onnx_cross_encoder`), before anything is scored.
mod check_session_signature;
mod not_the_judge_signature;

pub use check_session_signature::check_session_signature;
pub use not_the_judge_signature::NOT_THE_JUDGE_SIGNATURE;
