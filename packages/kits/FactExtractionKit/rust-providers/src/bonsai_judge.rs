//! The two Bonsai model judges on candle, in process (contract 2.0.1 C17):
//! `bonsai-heads-v1` and `bonsai-lora-v1`. Each returns P(true)
//! in [0, 1] for one fact on its span and nothing else.
//!
//! Both run Ternary Bonsai 1.7B (Qwen3) from the lab's exact Q4_0 GGUF
//! (`export_bonsai_gguf.py`): every 2-D weight is the canonical t · s16, which
//! Q4_0 holds exactly with d = s16 and q = 8 + t, so this port runs the same
//! weights as the Swift Core AI asset. candle's own `quantized_qwen3` returns
//! only logits and keeps its layers private, so this module carries its own
//! forward over the same GGUF tensors: it returns the final-norm hidden state
//! at the last token, and it can add a LoRA term beside a projection at run
//! time. The base is never re-quantized and an adapter is never merged
//! (merging would break the ternary weights).
//!
//! - heads: each of the three texts (`bonsai_judge_text::heads_texts`) is
//!   encoded once; the hidden states are L2-normalised and run through the
//!   state and answer heads (`e6_heads.make_head`, from `heads.safetensors`);
//!   P(true) = softmax over [s·cos(state, true), s·cos(state, false)] with
//!   s = min(exp(logit_scale), 100).
//! - LoRA: the chat prompt (`bonsai_judge_text::lora_prompt`) through the base
//!   with `scale · (x Aᵀ) Bᵀ` beside each adapted projection; P(true) =
//!   sigmoid(logsumexp(yes rows · h) − logsumexp(no rows · h)) over the tied LM
//!   head's 8 answer rows, which are read from the GGUF's `token_embd`.
//!
//! Swift twin: `CoreAIBonsaiHeadsJudge` / `CoreAIBonsaiLoRAJudge`
//! (`Sources/FactExtractionKitProviders/CoreAIBonsaiHeadsJudge.swift`,
//! `CoreAIBonsaiLoRAJudge.swift`, `CoreAIBonsaiBase.swift` and `BonsaiModelLoad.swift`).

mod adapter_pairs;
mod block;
mod bonsai_answer_ids;
mod bonsai_base;
mod bonsai_base_load_on;
mod bonsai_heads_ids;
mod bonsai_lora_ids;
mod bonsai_lora_last_blocks;
mod bonsai_lora_rank;
mod bonsai_lora_scale;
mod candle_bonsai_heads_judge;
mod candle_bonsai_lora_judge;
mod check_max_tokens;
mod check_tokenizer;
mod encode;
mod errors;
mod float_tensors;
mod gguf;
mod head;
mod norm;
mod projection;
mod quantized_rows;
mod rope_frequencies;
#[cfg(test)]
mod tests;

pub use bonsai_answer_ids::bonsai_answer_ids;
pub use bonsai_heads_ids::bonsai_heads_ids;
pub use bonsai_lora_ids::bonsai_lora_ids;
pub use bonsai_lora_last_blocks::BONSAI_LORA_LAST_BLOCKS;
pub use bonsai_lora_rank::BONSAI_LORA_RANK;
pub use bonsai_lora_scale::BONSAI_LORA_SCALE;
pub use candle_bonsai_heads_judge::CandleBonsaiHeadsJudge;
pub use candle_bonsai_lora_judge::CandleBonsaiLoRAJudge;
pub(crate) use check_tokenizer::check_tokenizer;
