use super::lora_claim;
use fact_extraction_kit::FactJudgeCandidate;

/// `e6_bonsai.PROMPT` with `{text}` and `{claim}` filled.
const LORA_PROMPT_HEAD: &str = "Source text:\n\"\"\"\n";
const LORA_PROMPT_CLAIM: &str = "\n\"\"\"\n\nClaim: ";
const LORA_PROMPT_TAIL: &str = "\n\nDoes the source text state this claim? Answer yes only if the text itself asserts it as true \
(not negated, not merely hoped, planned, asked or hypothetical, and not a different value). \
Otherwise answer no. Reply with exactly one word: yes or no.";

/// `e6_bonsai.encode`'s text before tokenizing: `PROMPT` as the single user
/// message of the Qwen3 chat template with `add_generation_prompt=True` and
/// `enable_thinking=False` (the template's empty think block). The span text
/// is used as given, as the lab's prompt uses `r['text']` unstripped.
pub fn lora_prompt(candidate: &FactJudgeCandidate, span_text: &str) -> String {
    format!(
        "<|im_start|>user\n{LORA_PROMPT_HEAD}{span_text}{LORA_PROMPT_CLAIM}{}{LORA_PROMPT_TAIL}<|im_end|>\n\
         <|im_start|>assistant\n<think>\n\n</think>\n\n",
        lora_claim(candidate)
    )
}
