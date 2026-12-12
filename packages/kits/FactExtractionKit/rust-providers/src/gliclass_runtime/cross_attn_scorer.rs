use candle_core::{Tensor, D};
use candle_nn::{layer_norm, linear, ops::softmax, LayerNorm, Linear, VarBuilder};

pub(super) struct CrossAttnScorer {
    q_norm: LayerNorm,
    kv_norm: LayerNorm,
    norm: LayerNorm,
    q: Linear,
    k: Linear,
    v: Linear,
    out: Linear,
    mlp0: Linear,
    mlp2: Linear,
    mlp4: Linear,
    heads: usize,
    hidden: usize,
}

impl CrossAttnScorer {
    pub(super) fn load(vb: VarBuilder<'_>, hidden: usize, heads: usize, mlp_width: usize) -> candle_core::Result<Self> {
        Ok(Self {
            q_norm: layer_norm(hidden, 1e-5, vb.pp("q_norm"))?,
            kv_norm: layer_norm(hidden, 1e-5, vb.pp("kv_norm"))?,
            norm: layer_norm(hidden, 1e-5, vb.pp("norm"))?,
            q: linear(hidden, hidden, vb.pp("q"))?,
            k: linear(hidden, hidden, vb.pp("k"))?,
            v: linear(hidden, hidden, vb.pp("v"))?,
            out: linear(hidden, hidden, vb.pp("out"))?,
            mlp0: linear(hidden * 2, mlp_width, vb.pp("score_mlp.0"))?,
            mlp2: linear(mlp_width, mlp_width / 2, vb.pp("score_mlp.2"))?,
            mlp4: linear(mlp_width / 2, 1, vb.pp("score_mlp.4"))?,
            heads,
            hidden,
        })
    }

    pub(super) fn forward(&self, text: &Tensor, labels: &Tensor, text_mask: &Tensor) -> candle_core::Result<Tensor> {
        let n = labels.dim(1)?;
        let t = text.dim(1)?;
        let q = self.split_heads(&labels.apply(&self.q_norm)?.apply(&self.q)?, n)?;
        let k = self.split_heads(&text.apply(&self.kv_norm)?.apply(&self.k)?, t)?;
        let v = self.split_heads(&text.apply(&self.v)?, t)?;
        let head_dim = self.hidden / self.heads;
        let scores = (q.matmul(&k.transpose(2, 3)?.contiguous()?)? / (head_dim as f64).sqrt())?;
        let kept = text_mask.ne(0u32)?.reshape((1, 1, 1, t))?.broadcast_as(scores.shape())?;
        let masked = Tensor::full(f32::NEG_INFINITY, scores.shape(), scores.device())?.to_dtype(scores.dtype())?;
        let context = softmax(&kept.where_cond(&scores, &masked)?, D::Minus1)?
            .matmul(&v)?
            .transpose(1, 2)?
            .reshape((1, n, self.hidden))?
            .apply(&self.out)?
            .apply(&self.norm)?;
        Tensor::cat(&[&context, labels], D::Minus1)?
            .apply(&self.mlp0)?
            .gelu_erf()?
            .apply(&self.mlp2)?
            .gelu_erf()?
            .apply(&self.mlp4)?
            .squeeze(2)?
            .squeeze(0)
    }

    fn split_heads(&self, rows: &Tensor, length: usize) -> candle_core::Result<Tensor> {
        rows.reshape((1, length, self.heads, self.hidden / self.heads))?.transpose(1, 2)?.contiguous()
    }
}
