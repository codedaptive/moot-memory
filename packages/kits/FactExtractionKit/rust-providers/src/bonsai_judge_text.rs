//! The text each Bonsai judge scores, rendered exactly as the model lab's
//! reference implementation (`extractor/e6_heads.py` and `extractor/e6_bonsai.py`), so the
//! token ids, and so the scores, are the lab's. Pure string work: no model, no tokenizer.
//! Swift twin: `Sources/FactExtractionKitProviders/BonsaiJudgeText.swift`;
//! both are pinned by `Tests/Conformance/fact_judge_models_v1.json`.

mod bonsai_heads_prompt_format;
mod bonsai_lora_prompt_format;
mod bonsai_text_token_cap;
mod heads_claim;
mod heads_texts;
mod is_python_space;
mod length_refusal;
mod lora_claim;
mod lora_no_words;
mod lora_prompt;
mod lora_yes_words;
mod python_json_string;
mod python_strip;
#[cfg(test)]
mod tests;

pub use bonsai_heads_prompt_format::BONSAI_HEADS_PROMPT_FORMAT;
pub use bonsai_lora_prompt_format::BONSAI_LORA_PROMPT_FORMAT;
pub use bonsai_text_token_cap::BONSAI_TEXT_TOKEN_CAP;
pub use heads_claim::heads_claim;
pub use heads_texts::heads_texts;
pub use is_python_space::is_python_space;
pub use length_refusal::length_refusal;
pub use lora_claim::lora_claim;
pub use lora_no_words::LORA_NO_WORDS;
pub use lora_prompt::lora_prompt;
pub use lora_yes_words::LORA_YES_WORDS;
pub use python_json_string::python_json_string;
pub use python_strip::python_strip;
