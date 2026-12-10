//! The cross-encoder contract the retrieval-time rerank stage codes against,
//! plus the one concrete scorer shape both ports ship: a `ProviderPairScorer`
//! that runs a pair-logit inference seam in batches and checks that every
//! span came back with exactly one finite logit.
//!
//! Logit values from a real model are allowed to differ by port (CoreML vs
//! candle); the SHAPE of this contract is what the two ports keep identical.
//! The scorer never sorts, never fuses and never truncates the span list:
//! selection and fusion belong to the stage in GeniusLocusKit.

mod default_pair_batch_size;
mod pair_inference;
mod provider_pair_scorer;

use super::compute_placement::ComputePlacement;
use super::cross_encoder_profile::CrossEncoderProfile;
use super::span_encoder::EncoderError;

pub use default_pair_batch_size::DEFAULT_PAIR_BATCH_SIZE;
pub use pair_inference::PairInference;
pub use provider_pair_scorer::ProviderPairScorer;

/// A cross encoder over (query, span) pairs.
///
/// `score` returns one finite relevance logit per span, in span order, so
/// `result.len() == spans.len()` always holds. An empty span list returns
/// an empty vector without touching the model. Higher is more relevant; the
/// scale is the model's own and is only ever compared within one call.
pub trait PairScorer: Send + Sync {
    /// The packaged profile this scorer serves.
    fn profile(&self) -> &CrossEncoderProfile;
    /// The inference runtime behind the scorer (`coreml`, `candle`, or a
    /// test double's own name); reported on every recall the stage runs.
    fn backend(&self) -> &str;
    /// Score every `(query, span)` pair.
    fn score(&self, query: &str, spans: &[&str]) -> Result<Vec<f32>, EncoderError>;
    /// Where the model runs, when its seam reports it (the ONNX seams; a
    /// candle seam asked for the engine or the GPU reports its CPU
    /// fallback); `None` for a seam with no report (candle asked for the
    /// CPU, test doubles), which the Brain layer prints as `cpu`.
    fn compute_placement(&self) -> Option<ComputePlacement> {
        None
    }
}
