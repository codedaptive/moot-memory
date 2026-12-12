//! Adapted from candle-transformers models::quantized_qwen2 (Apache-2.0 or MIT).

mod embedding_table;
mod layer_weights;
mod mlp;
mod nu_extract_qwen2;
mod nu_extract_qwen2_forward;
#[cfg(test)]
mod tests;

pub use nu_extract_qwen2::NuExtractQwen2;
