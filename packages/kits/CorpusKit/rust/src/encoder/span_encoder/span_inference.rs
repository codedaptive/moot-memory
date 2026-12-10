// span_inference.rs: `SpanInference`, the pooled-vector inference seam a `ProviderSpanEncoder` drives.

use super::EncoderError;
use crate::encoder::compute_placement::ComputePlacement;

/// The pooled-vector inference seam a `ProviderSpanEncoder` drives.
///
/// Implementations return one pooled (NOT yet normalised) vector per input
/// text, in input order. An empty text may return `vec![]`; the encoder
/// maps it to the zero vector. Everything else must be `spec.dim` floats.
pub trait SpanInference: Send + Sync {
    /// Pooled vectors for `texts`, one per text, same order.
    fn pooled_batch(&self, texts: &[&str]) -> Result<Vec<Vec<f32>>, EncoderError>;
    /// Where the seam's model runs; `None` when the runtime has no unit
    /// choice. See `SpanEncoder::compute_placement`.
    fn compute_placement(&self) -> Option<ComputePlacement> {
        None
    }
}
