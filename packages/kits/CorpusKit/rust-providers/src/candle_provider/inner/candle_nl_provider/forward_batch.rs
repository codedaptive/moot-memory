//! `CandleNLProvider::forward_batch` and `CandleNLProvider::embed_single_nonempty`.

use candle_core::{DType, IndexOp, Tensor};
use corpus_kit::encoder::Pooling;
use synapsekit::SynapseKitError;

use super::super::DIMENSION;
use super::CandleNLProvider;

impl CandleNLProvider {
    /// Run the BERT forward on a batch of (already-tokenized) encodings
    /// and return one 384-dim pooled float vector per input.
    ///
    /// Batched forward is the efficient path: candle's per-op overhead
    /// dominates at batch-size-1, so grouping non-empty texts into a
    /// single forward pass is the throughput strategy (see the `candle_provider` module doc).
    pub(super) fn forward_batch(&self, texts: &[&str]) -> Result<Vec<Vec<f32>>, SynapseKitError> {
        debug_assert!(!texts.is_empty(), "forward_batch: empty slice is a caller bug");
        let encodings = self
            .tokenizer
            .encode_batch(texts.iter().map(|t| t.to_string()).collect(), true)
            .map_err(|e| SynapseKitError::EmbeddingFailed(format!("tokenizing: {e}")))?;

        let batch = encodings.len();
        let seq_len = encodings[0].get_ids().len(); // pad-to-longest: uniform after BatchLongest
        let mut ids = Vec::with_capacity(batch * seq_len);
        let mut type_ids = Vec::with_capacity(batch * seq_len);
        let mut mask: Vec<u32> = Vec::with_capacity(batch * seq_len);
        for enc in &encodings {
            ids.extend_from_slice(enc.get_ids());
            type_ids.extend_from_slice(enc.get_type_ids());
            mask.extend_from_slice(enc.get_attention_mask());
        }

        let shape = (batch, seq_len);
        let input_ids = Tensor::from_vec(ids, shape, &self.device)
            .map_err(|e| SynapseKitError::EmbeddingFailed(e.to_string()))?;
        let token_type_ids = Tensor::from_vec(type_ids, shape, &self.device)
            .map_err(|e| SynapseKitError::EmbeddingFailed(e.to_string()))?;
        let attention_mask = Tensor::from_vec(mask, shape, &self.device)
            .map_err(|e| SynapseKitError::EmbeddingFailed(e.to_string()))?;

        let hidden = self
            .model
            .forward(&input_ids, &token_type_ids, Some(&attention_mask))
            .map_err(|e| SynapseKitError::EmbeddingFailed(e.to_string()))?; // (b, s, 384)

        let pooled = match self.pooling {
            Pooling::Cls => hidden
                .i((.., 0, ..))
                .map_err(|e| SynapseKitError::EmbeddingFailed(e.to_string()))?,
            Pooling::Mean => {
                // PAD positions contribute nothing, so batch padding cannot alter the vector.
                let mask_f = attention_mask
                    .to_dtype(DType::F32)
                    .and_then(|t| t.unsqueeze(2))
                    .map_err(|e| SynapseKitError::EmbeddingFailed(e.to_string()))?; // (b, s, 1)
                let summed = hidden
                    .broadcast_mul(&mask_f)
                    .and_then(|t| t.sum(1))
                    .map_err(|e| SynapseKitError::EmbeddingFailed(e.to_string()))?; // (b, 384)
                let counts = mask_f
                    .sum(1)
                    .map_err(|e| SynapseKitError::EmbeddingFailed(e.to_string()))?; // (b, 1)
                summed
                    .broadcast_div(&counts)
                    .map_err(|e| SynapseKitError::EmbeddingFailed(e.to_string()))?
            }
        };

        let vecs = pooled
            .to_vec2::<f32>()
            .map_err(|e| SynapseKitError::EmbeddingFailed(e.to_string()))?;
        for v in &vecs {
            if v.len() != DIMENSION {
                return Err(SynapseKitError::EmbeddingFailed(format!(
                    "dimension mismatch: expected {DIMENSION}, got {}",
                    v.len()
                )));
            }
        }
        Ok(vecs)
    }

    /// Embed one non-empty text. Delegates to `forward_batch` with
    /// a batch of 1. There is one call path, so single and batch encodes cannot drift.
    pub(super) fn embed_single_nonempty(&self, text: &str) -> Result<Vec<f32>, SynapseKitError> {
        let mut vecs = self.forward_batch(std::slice::from_ref(&text))?;
        Ok(vecs.pop().expect("batch of 1 always returns 1 vector"))
    }
}
