//! `cross-encoder-judge-v1` on `onnx`: the package's `model.onnx` run by ONNX
//! Runtime, taking one padded pair (`input_ids`, `attention_mask`, int64
//! [1, max_tokens]) and emitting `p_true` (float32) itself.
//!
//! ONNX Runtime is initialized only through `onnx_runtime_lib`, the process's
//! one owner of the library. The session uses ORT's default CPU execution
//! provider: no execution-provider preference is set, so the placement is the
//! CPU, with no fallback.
//!
//! `OnnxCrossEncoder` has no unit test: loading and scoring need ONNX Runtime
//! and a real `model.onnx`. Each of its two files names the integration tests
//! that exercise it: `onnx_cross_encoder/onnx_cross_encoder_impl.rs` (`load`)
//! and `onnx_cross_encoder/cross_encoder_scorer_for_onnx_cross_encoder.rs`
//! (`p_true`).
use ort::session::Session;
use std::sync::Mutex;

mod cross_encoder_scorer_for_onnx_cross_encoder;
mod onnx_cross_encoder_impl;

/// The judge's ONNX session. `Session::run` takes `&mut self`, so the
/// session sits behind a lock and chunks are scored one at a time.
pub struct OnnxCrossEncoder {
    session: Mutex<Session>,
}
