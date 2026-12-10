//! Candle-based in-process NL embedding provider: all-MiniLM-L6-v2.
//!
//! `CandleNLProvider` implements `synapsekit::EmbeddingProvider` using Hugging Face's
//! `candle` ML crate for BERT forward passes. The dense float embeddings feed the
//! float lane and project to binary Engrams. The Apple NaturalLanguage backend
//! produces different float values for the same text; that cross-backend
//! divergence is by design: the two backends are different runtimes.
//!
//! # Model
//!
//! `sentence-transformers/all-MiniLM-L6-v2` — Apache-2.0, 384-dim
//! pooled output. The weights must be on disk before use, placed there
//! by the caller; the crate never calls a network API. The pinned
//! revision is declared in [`MODEL_VERSION`].
//!
//! # CRITICAL: tokenizer padding override
//!
//! The model's shipped `tokenizer.json` contains a FIXED-LENGTH-128
//! padding configuration. If left in place, every single-text encode
//! pads to 128 tokens and the unmasked mean pooling would average
//! ~100+ `[PAD]` embedding vectors into the result, shifting each
//! component by ~0.04 — wrong vectors that would pass every smoke test.
//!
//! `span_tokenizer` (called by `CandleNLProvider::load`) overrides this with
//! `BatchLongest` padding plus
//! attention-masked mean pooling. Any future change to tokenizer
//! configuration MUST retain this override. The golden-pin test
//! `golden_pin_first_four_float_components` guards it:
//! a regression to the file's padding shifts those values by ~0.04.
//!
//! # Throughput
//!
//! Measured single-core throughput: about 104 texts/s with Apple Accelerate, and
//! about 32 texts/s on pure CPU (no BLAS). Indexing is offline, so the pure-CPU
//! rate is accepted for batch work. The `candle-accelerate` feature (Apple
//! Accelerate or Linux BLAS) gives the faster path. A Linux aarch64 measurement
//! with OpenBLAS is still open, so the candle path should not serve
//! latency-sensitive indexing on non-BLAS Linux hosts.
//!
//! # Compile guard
//!
//! This module is compiled ONLY when the `candle` Cargo feature is
//! enabled. The `EmbeddingModelConfig::CandleNL` variant in `corpus-kit`
//! is always present (it takes a `Box<dyn EmbeddingProvider>`); the
//! concrete provider here is optional.

#[cfg(feature = "candle")]
mod inner;

// Re-export the public surface under the `candle` feature, the same gate as the
// implementation; without the feature the module exports nothing.
#[cfg(feature = "candle")]
pub use inner::{
    span_tokenizer, CandleNLProvider, CANDLE_NL_PROJECTION_SEED, DIMENSION as CANDLE_NL_DIMENSION,
    MODEL_ID as CANDLE_NL_MODEL_ID, MODEL_VERSION as CANDLE_NL_MODEL_VERSION,
};

// ─────────────────────────────────────────────────────────────────────────────
// Tests
// ─────────────────────────────────────────────────────────────────────────────
//
// Tests that do NOT require model weights run whenever the `candle` feature is on — they exercise
// the provider interface via a stub. Tests that DO require weights are marked
// `#[ignore]` and run manually with:
//
//   cargo test --features candle -- --include-ignored candle_provider
//
// with MOOT_CANDLE_MODEL_DIR naming a directory that holds config.json, tokenizer.json and
// model.safetensors.

#[cfg(all(test, feature = "candle"))]
mod tests;
