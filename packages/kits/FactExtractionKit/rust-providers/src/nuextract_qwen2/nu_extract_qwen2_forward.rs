use candle_core::{Device, IndexOp, Module, Result, Tensor};

use super::NuExtractQwen2;

/// Prefill layers enqueued between two waits for the device (see `forward`).
const PREFILL_LAYERS_PER_WAIT: usize = 4;

impl NuExtractQwen2 {
    /// The causal mask for a `t`-token prefill: 1 above the diagonal.
    pub(super) fn mask(t: usize, device: &Device) -> Result<Tensor> {
        let mask: Vec<_> = (0..t).flat_map(|i| (0..t).map(move |j| u8::from(j > i))).collect();
        Tensor::from_slice(&mask, (t, t), device)
    }

    /// The last position's logits for `x` (batch, tokens) starting at
    /// `index_pos`, as candle's `ModelWeights::forward`.
    pub fn forward(&mut self, x: &Tensor, index_pos: usize) -> Result<Tensor> {
        let (_b_sz, seq_len) = x.dims2()?;
        let mask = if seq_len == 1 { None } else { Some(Self::mask(seq_len, x.device())?) };
        let mut layer_in = self.tok_embeddings.forward(x)?;
        for (index, layer) in self.layers.iter_mut().enumerate() {
            let x = layer_in;
            let residual = &x;
            let x = layer.attention_norm.forward(&x)?;
            let attn = layer.forward_attn(&x, mask.as_ref(), index_pos)?;
            let x = (attn + residual)?;
            let residual = &x;
            let x = layer.ffn_norm.forward(&x)?;
            let x = layer.mlp.forward(&x)?;
            layer_in = (x + residual)?;
            // A prefill enqueues every layer's work before the device runs it, so
            // without a wait the transients of all 24 layers are alive at once
            // (1.6 GiB over a 0.9 GiB model at 1,024 tokens). Waiting every
            // `PREFILL_LAYERS_PER_WAIT` layers bounds them; the kernels and their
            // order are unchanged, so the outputs are too. Decoding steps are one
            // token and are not waited on.
            if seq_len > 1 && (index + 1) % PREFILL_LAYERS_PER_WAIT == 0 { layer_in.device().synchronize()?; }
        }
        let x = self.norm.forward(&layer_in)?;
        let x = x.i((.., seq_len - 1, ..))?;
        self.output.forward(&x)
    }
}
