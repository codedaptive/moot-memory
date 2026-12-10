//! The NuExtract-1.5-tiny (Qwen2) forward the candle engine runs over a GGUF.
//!
//! Adapted from candle-transformers 0.9.2 `models::quantized_qwen2` (Apache-2.0
//! or MIT). Every forward operation is the same, in the same order and dtype,
//! so the outputs are bit-identical to candle's. Three things differ, each to
//! bound memory:
//!
//! - **One f32 embedding table.** The package's `token_embd.weight` is F16 and
//!   the output head is tied to it (the GGUF has no `output.weight`). The table
//!   is read a block of rows at a time, widened to f32 on the CPU (the exact
//!   f16-to-f32 conversion candle's dequantize also uses), uploaded once, and
//!   the embedding and the tied head share that one tensor, so one f32 table is
//!   resident rather than one per use. A package that does carry
//!   `output.weight` loads it as candle does.
//! - **Waits in a prefill.** A prefill enqueues all 24 layers' kernels before
//!   the device runs them, so without a wait every layer's transients are alive
//!   at once. `forward` waits for the device every `PREFILL_LAYERS_PER_WAIT`
//!   layers of a prefill, which bounds that peak at a small cost in time; a
//!   decoding step is one token and is not waited on.
//! - **No mask cache.** The product runs every prompt at its own length (up to
//!   the receipt's shape), so a cache of one causal mask per length would grow
//!   with each new length. The mask is built per prefill instead, with the same
//!   values.

mod embedding_table;
mod layer_weights;
mod mlp;
mod nu_extract_qwen2;
mod nu_extract_qwen2_forward;
#[cfg(test)]
mod tests;

pub use nu_extract_qwen2::NuExtractQwen2;
