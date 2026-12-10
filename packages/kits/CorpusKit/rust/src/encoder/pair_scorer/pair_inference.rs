// pair_inference.rs: `PairInference`, the pair-logit inference seam a `ProviderPairScorer` drives.

use crate::encoder::compute_placement::ComputePlacement;
use crate::encoder::span_encoder::EncoderError;

/// The pair-logit inference seam a `ProviderPairScorer` drives.
///
/// Implementations tokenize each pair, run the classifier and return the
/// raw logit per span in input order. The seam is text-in so that the
/// tokenizer stays with the runtime that owns the vocabulary, exactly as
/// `SpanInference` does for the sentence encoder.
pub trait PairInference: Send + Sync {
    /// The runtime's name (`coreml`, `candle`, or a test double's own name).
    fn backend(&self) -> &str;
    /// Raw logits for `spans` against `query`, one per span, same order.
    fn logits(&self, query: &str, spans: &[&str]) -> Result<Vec<f32>, EncoderError>;
    /// Where the seam's model runs; `None` when the seam has no report
    /// (candle asked for the CPU, test doubles). See
    /// `SpanEncoder::compute_placement`.
    fn compute_placement(&self) -> Option<ComputePlacement> {
        None
    }
}
