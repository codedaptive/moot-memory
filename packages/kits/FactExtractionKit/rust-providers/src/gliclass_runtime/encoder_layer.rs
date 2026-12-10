//! `EncoderLayer`: one ModernBERT encoder layer, with its rotary embedding.
use super::masks::{attention_mask, local_mask};
use candle_core::{DType, Device, Tensor, D};
use candle_nn::{layer_norm_no_bias, linear_no_bias, ops::softmax, LayerNorm, Linear, VarBuilder};

pub(super) struct EncoderLayer {
    qkv: Linear,
    attention_output: Linear,
    attention_norm: Option<LayerNorm>,
    mlp_input: Linear,
    mlp_output: Linear,
    mlp_norm: LayerNorm,
}

impl EncoderLayer {
    pub(super) fn load(
        vb: VarBuilder<'_>,
        hidden: usize,
        intermediate: usize,
        eps: f64,
    ) -> candle_core::Result<Self> {
        Ok(Self {
            qkv: linear_no_bias(hidden, hidden * 3, vb.pp("attn.Wqkv"))?,
            attention_output: linear_no_bias(hidden, hidden, vb.pp("attn.Wo"))?,
            attention_norm: if vb.contains_tensor("attn_norm.weight") {
                Some(layer_norm_no_bias(hidden, eps, vb.pp("attn_norm"))?)
            } else {
                None
            },
            mlp_input: linear_no_bias(hidden, intermediate * 2, vb.pp("mlp.Wi"))?,
            mlp_output: linear_no_bias(intermediate, hidden, vb.pp("mlp.Wo"))?,
            mlp_norm: layer_norm_no_bias(hidden, eps, vb.pp("mlp_norm"))?,
        })
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn forward(
        &self,
        xs: &Tensor,
        attention: &Tensor,
        seq_len: usize,
        heads: usize,
        theta: f64,
        local_radius: Option<usize>,
        _eps: f64,
    ) -> candle_core::Result<Tensor> {
        let (_, _, hidden) = xs.dims3()?;
        let residual = xs.clone();
        let normalized = match &self.attention_norm {
            Some(norm) => xs.apply(norm)?,
            None => xs.clone(),
        };
        let qkv = normalized
            .apply(&self.qkv)?
            .reshape((1, seq_len, 3, heads, hidden / heads))?
            .permute((2, 0, 3, 1, 4))?;
        let mut query = qkv.get(0)?;
        let mut key = qkv.get(1)?;
        let value = qkv.get(2)?;
        let rope = rope_cos_sin(seq_len, hidden / heads, theta, xs.device(), xs.dtype())?;
        query = apply_half_rope(&query, &rope.0, &rope.1)?;
        key = apply_half_rope(&key, &rope.0, &rope.1)?;
        let mut mask = attention_mask(attention, seq_len)?;
        if let Some(radius) = local_radius {
            mask = mask.broadcast_add(&local_mask(seq_len, radius, xs.device())?)?;
        }
        let scores = (query * ((hidden / heads) as f64).powf(-0.5))?
            .matmul(&key.transpose(D::Minus2, D::Minus1)?)?
            .broadcast_add(&mask)?;
        let attended = softmax(&scores, D::Minus1)?
            .matmul(&value)?
            .transpose(1, 2)?
            .reshape((1, seq_len, hidden))?
            .apply(&self.attention_output)?;
        let xs = (&residual + attended)?;
        let mlp_residual = xs.clone();
        let mlp = xs
            .apply(&self.mlp_norm)?
            .apply(&self.mlp_input)?
            .chunk(2, D::Minus1)?;
        let mlp = (&mlp[0].gelu_erf()? * &mlp[1])?.apply(&self.mlp_output)?;
        &mlp_residual + mlp
    }
}

fn rope_cos_sin(
    seq_len: usize,
    head_dim: usize,
    theta: f64,
    device: &Device,
    dtype: DType,
) -> candle_core::Result<(Tensor, Tensor)> {
    let half = head_dim / 2;
    let mut cos = Vec::with_capacity(seq_len * head_dim);
    let mut sin = Vec::with_capacity(seq_len * head_dim);
    for position in 0..seq_len {
        let mut row_cos = Vec::with_capacity(half);
        let mut row_sin = Vec::with_capacity(half);
        for dimension in 0..half {
            let angle = position as f64 / theta.powf((2 * dimension) as f64 / head_dim as f64);
            row_cos.push(angle.cos() as f32);
            row_sin.push(angle.sin() as f32);
        }
        cos.extend(row_cos.iter().copied());
        cos.extend(row_cos);
        sin.extend(row_sin.iter().copied());
        sin.extend(row_sin);
    }
    let cos = Tensor::from_vec(cos, (1, 1, seq_len, head_dim), device)?.to_dtype(dtype)?;
    let sin = Tensor::from_vec(sin, (1, 1, seq_len, head_dim), device)?.to_dtype(dtype)?;
    Ok((cos, sin))
}

fn apply_half_rope(xs: &Tensor, cos: &Tensor, sin: &Tensor) -> candle_core::Result<Tensor> {
    let parts = xs.chunk(2, D::Minus1)?;
    let negative = (&parts[1] * -1.0)?;
    let rotated = Tensor::cat(&[negative, parts[0].clone()], D::Minus1)?;
    xs.broadcast_mul(cos)?
        .broadcast_add(&rotated.broadcast_mul(sin)?)
}
