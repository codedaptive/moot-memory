use super::encode::encode;
use crate::bonsai_judge_text::lora_prompt;
use fact_extraction_kit::{FactExtractionError, FactJudgeCandidate};
use tokenizers::Tokenizer;

/// `lora_prompt` as token ids, never cut (`e6_bonsai.encode` refuses an
/// overlong prompt rather than truncating; the judge refuses one over the
/// package's `max_tokens`).
pub fn bonsai_lora_ids(
    tokenizer: &Tokenizer,
    candidate: &FactJudgeCandidate,
    span_text: &str,
) -> Result<Vec<u32>, FactExtractionError> {
    encode(tokenizer, &lora_prompt(candidate, span_text))
}
