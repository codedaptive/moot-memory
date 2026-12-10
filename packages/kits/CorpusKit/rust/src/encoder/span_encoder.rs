//! The encoder contract the recall rerank stage and the `spanEncode` duty
//! code against, plus the one concrete encoder shape both ports ship: a
//! `ProviderSpanEncoder` that applies the spec's prefixes, runs a pooled
//! inference seam in batches and L2-normalises every vector through the
//! substrate's conformance-gated `float_vec_ops::l2_normalize`.
//!
//! Float values from a real model are allowed to differ by port (CoreML vs
//! candle); the SHAPE of this contract is what the two ports keep identical.

mod configured_encode_threads;
mod default_encoder_batch_size;
mod embedding_provider_span_inference;
mod encode_threads_environment_key;
mod encoder_error;
mod provider_span_encoder;
mod provider_span_encoder_impl;
mod span_inference;

use super::compute_placement::ComputePlacement;
use super::spec::EncoderModelSpec;

pub use configured_encode_threads::configured_encode_threads;
pub use default_encoder_batch_size::DEFAULT_ENCODER_BATCH_SIZE;
pub use embedding_provider_span_inference::EmbeddingProviderSpanInference;
pub use encode_threads_environment_key::ENCODE_THREADS_ENVIRONMENT_KEY;
pub use encoder_error::EncoderError;
pub use provider_span_encoder::ProviderSpanEncoder;
pub use span_inference::SpanInference;

/// A sentence encoder over span text.
///
/// `encode_query` applies `spec.query_prefix`; `encode_spans` applies
/// `spec.doc_prefix` to each span. Both return L2-normalised vectors of
/// `spec.dim` floats. An empty input string yields the all-zero vector of
/// `spec.dim` (no direction), never an error.
pub trait SpanEncoder: Send + Sync {
    /// The registry row this encoder serves.
    fn spec(&self) -> &EncoderModelSpec;
    /// Encode one query: prefix, pool, L2-normalise.
    fn encode_query(&self, text: &str) -> Result<Vec<f32>, EncoderError>;
    /// Encode spans in order: prefix each, pool, L2-normalise. Output count
    /// and order equal the input's.
    fn encode_spans(&self, spans: &[&str]) -> Result<Vec<Vec<f32>>, EncoderError>;
    /// Where the model runs, when its seam reports it (the ONNX seams; a
    /// candle seam asked for the engine or the GPU reports its CPU
    /// fallback); `None` for a seam with no report (candle asked for the
    /// CPU, test doubles), which the Brain layer prints as `cpu`.
    fn compute_placement(&self) -> Option<ComputePlacement> {
        None
    }
}
