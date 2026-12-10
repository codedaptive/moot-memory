use super::block::Block;
use super::bonsai_base::BonsaiBase;
use super::errors::{failed, invalid};
use super::gguf::Gguf;
use super::quantized_rows::QuantizedRows;
use super::rope_frequencies::rope_frequencies;
use super::BONSAI_LORA_LAST_BLOCKS;
use candle_core::quantized::gguf_file;
use candle_core::{Device, Tensor};
use fact_extraction_kit::FactExtractionError;
use std::collections::BTreeMap;
use std::fs::File;
use std::path::Path;

impl BonsaiBase {
    /// The base from `gguf`, with the LoRA pairs in `adapter` (keyed
    /// `layers.<i>.<key>`) beside their projections, taking texts of up to
    /// `max_tokens` tokens (checked by the judges before they call this). Any
    /// missing tensor, metadata key or shape mismatch is `InvalidRequest`.
    /// The judges pass each compute-ladder rung's device (`candle_ladder`: the
    /// GPU, then the CPU); the gated CPU parity test passes the CPU.
    pub(super) fn load_on(
        gguf: &Path,
        mut adapter: BTreeMap<String, (Tensor, Tensor)>,
        device: Device,
        max_tokens: usize,
    ) -> Result<Self, FactExtractionError> {
        let mut file = File::open(gguf).map_err(|_| invalid("the base GGUF is unreadable"))?;
        let content = gguf_file::Content::read(&mut file).map_err(|_| invalid("the base GGUF is invalid"))?;
        let meta_u = |key: &str| -> Result<usize, FactExtractionError> {
            content.metadata.get(key).and_then(|v| v.to_u32().ok()).map(|v| v as usize).ok_or_else(|| invalid(format!("the GGUF has no {key}")))
        };
        // A number stored as f32 or as an integer (llama.cpp writes the YaRN original context length as u32).
        let meta_f = |key: &str| -> Result<f64, FactExtractionError> {
            let value = content.metadata.get(key).ok_or_else(|| invalid(format!("the GGUF has no {key}")))?;
            value.to_f32().map(|v| v as f64).or_else(|_| value.to_u32().map(|v| v as f64))
                .map_err(|_| invalid(format!("the GGUF's {key} is not a number")))
        };
        if content.metadata.get("general.architecture").and_then(|v| v.to_string().ok()).map(String::as_str) != Some("qwen3") {
            return Err(invalid("the base GGUF is not a qwen3 model"));
        }
        let layers = meta_u("qwen3.block_count")?;
        let hidden = meta_u("qwen3.embedding_length")?;
        let heads = meta_u("qwen3.attention.head_count")?;
        let kv_heads = meta_u("qwen3.attention.head_count_kv")?;
        let head_dim = meta_u("qwen3.attention.key_length")?;
        let eps = meta_f("qwen3.attention.layer_norm_rms_epsilon")? as f32;
        let theta = meta_f("qwen3.rope.freq_base")?;
        let yarn = match content.metadata.get("qwen3.rope.scaling.type").and_then(|v| v.to_string().ok()).map(String::as_str) {
            None => None,
            Some("yarn") => Some((meta_f("qwen3.rope.scaling.factor")?, meta_f("qwen3.rope.scaling.original_context_length")?)),
            Some(other) => return Err(invalid(format!("unsupported rope scaling {other}"))),
        };
        // Zero is checked first: the counts come from the file, and `heads % kv_heads` would divide by it.
        if hidden == 0 || heads == 0 || kv_heads == 0 || head_dim == 0
            || layers < BONSAI_LORA_LAST_BLOCKS || heads % kv_heads != 0 || head_dim % 2 != 0 {
            return Err(invalid("the base GGUF has an unexpected shape"));
        }
        let lora_on = !adapter.is_empty();
        let mut blocks = Vec::with_capacity(layers);
        let q_out = heads * head_dim;
        let kv_out = kv_heads * head_dim;
        let ffn = meta_u("qwen3.feed_forward_length")?;
        for i in 0..layers {
            let adapted = lora_on && i >= layers - BONSAI_LORA_LAST_BLOCKS;
            let slot = |key: &str| adapted.then(|| format!("layers.{i}.{key}"));
            let p = format!("blk.{i}");
            let mut g = Gguf { content: &content, file: &mut file, device: &device, eps };
            blocks.push(Block {
                attn_norm: g.norm(&format!("{p}.attn_norm.weight"))?,
                q_norm: g.norm(&format!("{p}.attn_q_norm.weight"))?,
                k_norm: g.norm(&format!("{p}.attn_k_norm.weight"))?,
                ffn_norm: g.norm(&format!("{p}.ffn_norm.weight"))?,
                q: g.projection(&format!("{p}.attn_q.weight"), q_out, hidden, slot("self_attn.q_proj"), &mut adapter)?,
                k: g.projection(&format!("{p}.attn_k.weight"), kv_out, hidden, slot("self_attn.k_proj"), &mut adapter)?,
                v: g.projection(&format!("{p}.attn_v.weight"), kv_out, hidden, slot("self_attn.v_proj"), &mut adapter)?,
                o: g.projection(&format!("{p}.attn_output.weight"), hidden, q_out, slot("self_attn.o_proj"), &mut adapter)?,
                gate: g.projection(&format!("{p}.ffn_gate.weight"), ffn, hidden, slot("mlp.gate_proj"), &mut adapter)?,
                up: g.projection(&format!("{p}.ffn_up.weight"), ffn, hidden, slot("mlp.up_proj"), &mut adapter)?,
                down: g.projection(&format!("{p}.ffn_down.weight"), hidden, ffn, slot("mlp.down_proj"), &mut adapter)?,
            });
        }
        if let Some(extra) = adapter.keys().next() {
            return Err(invalid(format!("the adapter names {extra}, which is not an adapted projection")));
        }
        let mut g = Gguf { content: &content, file: &mut file, device: &device, eps };
        let norm = g.norm("output_norm.weight")?;
        // The embedding stays on the CPU as Q4_0 bytes; only the rows a call reads are expanded.
        let embedding = QuantizedRows::new(&g.tensor("token_embd.weight", &Device::Cpu)?)?;
        if embedding.cols != hidden {
            return Err(invalid("token_embd width differs from the embedding length"));
        }
        let (inv_freq, attention_factor) = rope_frequencies(head_dim, theta, yarn);
        let positions = max_tokens;
        let mut cos = Vec::with_capacity(positions * inv_freq.len());
        let mut sin = Vec::with_capacity(positions * inv_freq.len());
        for t in 0..positions {
            for f in &inv_freq {
                let angle = t as f32 * f;
                cos.push(angle.cos() * attention_factor);
                sin.push(angle.sin() * attention_factor);
            }
        }
        let half = inv_freq.len();
        Ok(Self {
            cos: Tensor::from_vec(cos, (positions, half), &device).map_err(failed)?,
            sin: Tensor::from_vec(sin, (positions, half), &device).map_err(failed)?,
            device,
            embedding,
            blocks,
            norm,
            max_tokens,
            heads,
            kv_heads,
            head_dim,
        })
    }
}
