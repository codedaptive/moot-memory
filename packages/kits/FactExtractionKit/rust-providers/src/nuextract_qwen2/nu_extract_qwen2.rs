use std::io::{Read, Seek};

use candle_core::quantized::{gguf_file, QMatMul};
use candle_core::{DType, Device, Result, Tensor};
use candle_nn::Embedding;
use candle_transformers::quantized_nn::RmsNorm;

use super::embedding_table::embedding_table;
use super::layer_weights::LayerWeights;
use super::mlp::Mlp;

/// The loaded model: the shared embedding table, the layers, the final norm
/// and the output head.
pub struct NuExtractQwen2 {
    pub(super) tok_embeddings: Embedding,
    pub(super) layers: Vec<LayerWeights>,
    pub(super) norm: RmsNorm,
    pub(super) output: QMatMul,
}

fn precompute_freqs_cis(head_dim: usize, freq_base: f32, context_length: usize, device: &Device) -> Result<(Tensor, Tensor)> {
    let theta: Vec<_> = (0..head_dim).step_by(2).map(|i| 1f32 / freq_base.powf(i as f32 / head_dim as f32)).collect();
    let theta = Tensor::new(theta.as_slice(), device)?;
    let idx_theta = Tensor::arange(0, context_length as u32, device)?
        .to_dtype(DType::F32)?
        .reshape((context_length, 1))?
        .matmul(&theta.reshape((1, theta.elem_count()))?)?;
    Ok((idx_theta.cos()?, idx_theta.sin()?))
}

impl NuExtractQwen2 {
    /// The model from a parsed GGUF over `reader`, on `device`. Any missing
    /// tensor or metadata key is an error.
    pub fn from_gguf<R: Seek + Read>(ct: gguf_file::Content, reader: &mut R, device: &Device) -> Result<Self> {
        let md_get = |s: &str| match ct.metadata.get(s) {
            None => candle_core::bail!("cannot find {s} in metadata"),
            Some(v) => Ok(v),
        };
        let head_count = md_get("qwen2.attention.head_count")?.to_u32()? as usize;
        let head_count_kv = md_get("qwen2.attention.head_count_kv")?.to_u32()? as usize;
        let embedding_length = md_get("qwen2.embedding_length")?.to_u32()? as usize;
        let context_length = md_get("qwen2.context_length")?.to_u32()? as usize;
        let block_count = md_get("qwen2.block_count")?.to_u32()? as usize;
        let rms_norm_eps = md_get("qwen2.attention.layer_norm_rms_epsilon")?.to_f32()? as f64;
        let rope_freq_base = md_get("qwen2.rope.freq_base").and_then(|m| m.to_f32()).unwrap_or(10000f32);
        // The header's head counts divide below (`head_dim`, `repeat_kv`): a
        // zero or non-dividing count is refused here, before it can panic.
        if head_count == 0 || head_count_kv == 0 || head_count % head_count_kv != 0 || embedding_length % head_count != 0 {
            candle_core::bail!("the GGUF head counts {head_count}/{head_count_kv} do not divide its embedding length {embedding_length}");
        }
        let head_dim = embedding_length / head_count;
        let neg_inf = Tensor::new(f32::NEG_INFINITY, device)?;

        let table = embedding_table(&ct, reader, device)?;
        let norm = RmsNorm::from_qtensor(ct.tensor(reader, "output_norm.weight", device)?, rms_norm_eps)?;
        let output = if ct.tensor_infos.contains_key("output.weight") {
            QMatMul::from_qtensor(ct.tensor(reader, "output.weight", device)?)?
        } else {
            // The tied head is the embedding table itself: the f32 values candle's
            // `QMatMul::from_qtensor` would have dequantized, sharing storage.
            QMatMul::Tensor(table.clone())
        };
        let (cos, sin) = precompute_freqs_cis(head_dim, rope_freq_base, context_length, device)?;
        let mut layers = Vec::with_capacity(block_count);
        for layer_idx in 0..block_count {
            let prefix = format!("blk.{layer_idx}");
            let qmatmul = |name: &str, reader: &mut R| -> Result<QMatMul> {
                QMatMul::from_qtensor(ct.tensor(reader, &format!("{prefix}.{name}"), device)?)
            };
            let dense = |name: &str, reader: &mut R| -> Result<Tensor> {
                ct.tensor(reader, &format!("{prefix}.{name}"), device)?.dequantize(device)
            };
            let attention_wq = qmatmul("attn_q.weight", reader)?;
            let attention_wk = qmatmul("attn_k.weight", reader)?;
            let attention_wv = qmatmul("attn_v.weight", reader)?;
            let attention_bq = dense("attn_q.bias", reader)?;
            let attention_bk = dense("attn_k.bias", reader)?;
            let attention_bv = dense("attn_v.bias", reader)?;
            let attention_wo = qmatmul("attn_output.weight", reader)?;
            let mlp = Mlp {
                feed_forward_w1: qmatmul("ffn_gate.weight", reader)?,
                feed_forward_w2: qmatmul("ffn_down.weight", reader)?,
                feed_forward_w3: qmatmul("ffn_up.weight", reader)?,
            };
            let attention_norm = RmsNorm::from_qtensor(ct.tensor(reader, &format!("{prefix}.attn_norm.weight"), device)?, rms_norm_eps)?;
            let ffn_norm = RmsNorm::from_qtensor(ct.tensor(reader, &format!("{prefix}.ffn_norm.weight"), device)?, rms_norm_eps)?;
            layers.push(LayerWeights {
                attention_wq, attention_wk, attention_wv, attention_bq, attention_bk, attention_bv, attention_wo,
                attention_norm, mlp, ffn_norm, n_head: head_count, n_kv_head: head_count_kv, head_dim,
                cos: cos.clone(), sin: sin.clone(), neg_inf: neg_inf.clone(), kv_cache: None,
            });
        }
        Ok(Self { tok_embeddings: Embedding::new(table, embedding_length), layers, norm, output })
    }
}
