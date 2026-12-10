//! `CandleNLProvider`'s `EmbeddingProvider` impl.

use engram_lib::Engram;
use substrate_ml::float_simhash;
use synapsekit::{EmbeddingProvider, SynapseKitError};
// SynapseKitError is used in the embed, embed_float, embed_pair and embed_batch
// return types. EmbeddingProvider is implemented for CandleNLProvider here.

use super::super::{MODEL_ID, MODEL_VERSION};
use super::CandleNLProvider;

// ─────────────────────────────────────────────────────────────────────────
// DO NOT REIMPLEMENT SUBSTRATE MATH.
//
// The SimHash projection below uses `substrate_ml::float_simhash::project`
// (the conformance-gated, bit-identical Swift+Rust primitive). Do not
// hand-roll a projection.
// ─────────────────────────────────────────────────────────────────────────

impl EmbeddingProvider for CandleNLProvider {
    fn model_id(&self) -> &str {
        MODEL_ID
    }

    fn model_version(&self) -> &str {
        MODEL_VERSION
    }

    /// Produce a 256-bit engram for `text`.
    ///
    /// Empty input returns `Engram::ZERO` per the `EmbeddingProvider`
    /// contract without touching the inference seam.
    fn embed(&self, text: &str) -> Result<Engram, SynapseKitError> {
        if text.is_empty() {
            return Ok(Engram::ZERO);
        }
        let pooled = self.embed_single_nonempty(text)?;
        // float_simhash::project is the conformance-gated, bit-identical
        // Swift/Rust SimHash primitive; do NOT replace with a local impl.
        Ok(float_simhash::project(&pooled, self.projection_seed))
    }

    /// Return the raw 384-dim unnormalized pooled vector.
    ///
    /// Unnormalized by design:
    /// `float_simhash` is scale-invariant, and normalization is opt-in
    /// at the benchmark level via `--normalize`. Empty input returns
    /// `vec![]` (no dense direction for the empty string).
    fn embed_float(&self, text: &str) -> Result<Vec<f32>, SynapseKitError> {
        if text.is_empty() {
            return Ok(Vec::new());
        }
        self.embed_single_nonempty(text)
    }

    /// Produce both the binary engram and the float vector from a SINGLE
    /// forward pass. Empty input returns `(Engram::ZERO, vec![])` without
    /// touching inference.
    fn embed_pair(&self, text: &str) -> Result<(Engram, Vec<f32>), SynapseKitError> {
        if text.is_empty() {
            return Ok((Engram::ZERO, Vec::new()));
        }
        let pooled = self.embed_single_nonempty(text)?;
        let engram = float_simhash::project(&pooled, self.projection_seed);
        Ok((engram, pooled))
    }

    /// Batched embed — override the default sequential path with a single
    /// candle forward pass over all non-empty texts.
    ///
    /// Empty texts are short-circuited to `Engram::ZERO` without reaching
    /// the model. Non-empty texts are collected, forwarded in one batch,
    /// projected, and merged back at their original positions.
    fn embed_batch(&self, texts: &[&str]) -> Result<Vec<Engram>, SynapseKitError> {
        if texts.is_empty() {
            return Ok(Vec::new());
        }
        // Partition: track positions of non-empty texts for merge-back.
        let mut positions: Vec<usize> = Vec::new();
        let mut nonempty: Vec<&str> = Vec::new();
        for (i, &t) in texts.iter().enumerate() {
            if !t.is_empty() {
                positions.push(i);
                nonempty.push(t);
            }
        }

        // All empty → short-circuit.
        if nonempty.is_empty() {
            return Ok(vec![Engram::ZERO; texts.len()]);
        }

        // Single forward pass over all non-empty texts.
        let pooled_vecs = self.forward_batch(&nonempty)?;

        // Build output: ZERO for empty slots, projected engram for rest.
        let mut out = vec![Engram::ZERO; texts.len()];
        for (pos, pooled) in positions.into_iter().zip(pooled_vecs) {
            out[pos] = float_simhash::project(&pooled, self.projection_seed);
        }
        Ok(out)
    }
}
