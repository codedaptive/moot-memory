//! `PairScorerFactory` — model directory → `PairScorer`.
//!
//! Lives in `corpus-kit-providers` (not the `corpus-kit` core) because it
//! instantiates the concrete runtimes (ONNX Runtime by default, candle by
//! the `MOOTX01_ENCODER_RUNTIME=candle` setting); the contract types it returns live
//! in `corpus_kit::encoder` so the rerank stage never depends on this
//! crate's optional ML runtime.

mod load_runtime;
mod make;
mod make_with_accounting;

/// Builds pair scorers from model directories.
pub struct PairScorerFactory;
