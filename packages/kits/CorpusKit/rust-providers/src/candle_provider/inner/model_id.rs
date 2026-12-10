//! `MODEL_ID`.

/// Stable model ID reported by the provider and used to tag stored
/// vectors. Distinct from the seam-based `MiniLMTextProvider`'s
/// `"minilm-v6"` because these providers use different backends (Candle
/// vs host-supplied seam) and will produce different float vectors.
pub const MODEL_ID: &str = "candle-minilm-l6-v2";
