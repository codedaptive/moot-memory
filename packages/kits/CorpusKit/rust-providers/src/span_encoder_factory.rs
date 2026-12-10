//! `SpanEncoderFactory` — model directory → `SpanEncoder`.
//!
//! Lives in `corpus-kit-providers` (not the `corpus-kit` core) because it
//! instantiates the concrete runtimes (ONNX Runtime by default, candle by
//! the `MOOTX01_ENCODER_RUNTIME=candle` setting); the contract types it returns
//! live in `corpus_kit::encoder` so the recall stage and the duty never
//! depend on this crate's optional ML runtime.

mod load_runtime;
mod make;
mod make_with_accounting;
mod vocabulary_file_name;

pub use vocabulary_file_name::VOCABULARY_FILE_NAME;

/// Builds span encoders from model directories.
pub struct SpanEncoderFactory;
