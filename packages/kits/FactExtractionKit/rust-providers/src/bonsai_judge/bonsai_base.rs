use super::block::Block;
use super::errors::failed;
use super::norm::Norm;
use super::quantized_rows::QuantizedRows;
use crate::bonsai_judge_text::length_refusal;
use candle_core::{Device, Tensor};
use fact_extraction_kit::FactExtractionError;

/// Ternary Bonsai's Qwen3 body over the GGUF: the final-norm hidden state at
/// the last token of one unpadded sequence. No KV cache: each text is encoded
/// once, as the lab does.
pub(super) struct BonsaiBase {
    pub(super) device: Device,
    pub(super) embedding: QuantizedRows,
    pub(super) blocks: Vec<Block>,
    pub(super) norm: Norm,
    pub(super) heads: usize,
    pub(super) kv_heads: usize,
    pub(super) head_dim: usize,
    /// The package's `max_tokens`: the longest text this base takes.
    pub(super) max_tokens: usize,
    /// cos and sin of the rotary angles for positions 0..max_tokens, [positions, head_dim / 2],
    /// already multiplied by the YaRN attention factor.
    pub(super) cos: Tensor,
    pub(super) sin: Tensor,
}

impl BonsaiBase {
    /// The final-norm hidden state at the last of `ids` (1 to `max_tokens` tokens).
    pub(super) fn last_hidden(&self, ids: &[u32]) -> Result<Vec<f32>, FactExtractionError> {
        self.check(ids)?;
        self.forward(ids).map_err(failed)
    }

    /// `ids` fits this base: not empty, and no longer than the package's `max_tokens`
    /// (`length_refusal`, the reason Swift gives too).
    pub(super) fn check(&self, ids: &[u32]) -> Result<(), FactExtractionError> {
        if ids.is_empty() {
            return Err(failed("a judge text has no tokens"));
        }
        match length_refusal(ids.len(), self.max_tokens) {
            Some(reason) => Err(FactExtractionError::InferenceFailed(reason)),
            None => Ok(()),
        }
    }

    /// The base's forward over `ids`. On Metal the kernels of every layer are
    /// enqueued before the device runs them, so without a wait every layer's
    /// transients (the `l × l` scores of each head, the FFN activations) are
    /// alive at once: the judge's live test at up to `max_tokens` peaked at
    /// 3,398 MiB. The forward waits for the device every `LAYERS_PER_WAIT`
    /// layers, as the NuExtract engine's prefill does
    /// (`nuextract_qwen2::PREFILL_LAYERS_PER_WAIT`); a wait changes no value.
    fn forward(&self, ids: &[u32]) -> candle_core::Result<Vec<f32>> {
        let l = ids.len();
        let mut h = self.embedding.gather(ids, &self.device).map_err(|e| candle_core::Error::Msg(e.to_string()))?.unsqueeze(0)?;
        // Causal: position i attends to 0..=i (HF's eager mask, -inf above the diagonal).
        let mask: Vec<f32> = (0..l).flat_map(|i| (0..l).map(move |j| if j <= i { 0.0 } else { f32::NEG_INFINITY })).collect();
        let mask = Tensor::from_vec(mask, (1, 1, l, l), &self.device)?;
        let cos = self.cos.narrow(0, 0, l)?;
        let sin = self.sin.narrow(0, 0, l)?;
        let groups = self.heads / self.kv_heads;
        let scale = 1.0 / (self.head_dim as f64).sqrt();
        for (index, block) in self.blocks.iter().enumerate() {
            if index > 0 && index % LAYERS_PER_WAIT == 0 { h.device().synchronize()?; }
            let x = block.attn_norm.forward(&h)?;
            let q = block.q.forward(&x)?.reshape((1, l, self.heads, self.head_dim))?;
            let k = block.k.forward(&x)?.reshape((1, l, self.kv_heads, self.head_dim))?;
            let v = block.v.forward(&x)?.reshape((1, l, self.kv_heads, self.head_dim))?;
            // Qwen3 normalises each head's q and k before the rotation.
            let q = block.q_norm.forward(&q)?.transpose(1, 2)?.contiguous()?;
            let k = block.k_norm.forward(&k)?.transpose(1, 2)?.contiguous()?;
            let v = v.transpose(1, 2)?.contiguous()?;
            let q = candle_nn::rotary_emb::rope(&q, &cos, &sin)?;
            let k = candle_nn::rotary_emb::rope(&k, &cos, &sin)?;
            let k = candle_transformers::utils::repeat_kv(k, groups)?.contiguous()?;
            let v = candle_transformers::utils::repeat_kv(v, groups)?.contiguous()?;
            let scores = (q.matmul(&k.t()?)? * scale)?.broadcast_add(&mask)?;
            let probs = candle_nn::ops::softmax_last_dim(&scores)?;
            let context = probs.matmul(&v)?.transpose(1, 2)?.reshape((1, l, self.heads * self.head_dim))?;
            h = (h + block.o.forward(&context)?)?;
            let x = block.ffn_norm.forward(&h)?;
            let gated = (candle_nn::ops::silu(&block.gate.forward(&x)?)? * block.up.forward(&x)?)?;
            h = (h + block.down.forward(&gated)?)?;
        }
        let last = self.norm.forward(&h.narrow(1, l - 1, 1)?)?;
        last.flatten_all()?.to_device(&Device::Cpu)?.to_vec1::<f32>()
    }
}

/// Layers enqueued between two waits for the device in a forward (see
/// `BonsaiBase::forward`); the NuExtract engine's prefill waits every 4 too.
const LAYERS_PER_WAIT: usize = 4;
