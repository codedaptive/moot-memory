use super::encode::encode;
use super::errors::invalid;
use crate::bonsai_judge_text::{LORA_NO_WORDS, LORA_YES_WORDS};
use fact_extraction_kit::FactExtractionError;
use tokenizers::Tokenizer;

/// `e6_bonsai.answer_ids`: the sorted distinct first tokens of the yes words
/// and of the no words.
pub fn bonsai_answer_ids(tokenizer: &Tokenizer) -> Result<(Vec<u32>, Vec<u32>), FactExtractionError> {
    let first = |words: [&str; 4]| -> Result<Vec<u32>, FactExtractionError> {
        let mut ids = Vec::new();
        for word in words {
            let id = *encode(tokenizer, word)?.first().ok_or_else(|| invalid("an answer word has no token"))?;
            if !ids.contains(&id) {
                ids.push(id);
            }
        }
        ids.sort_unstable();
        Ok(ids)
    };
    Ok((first(LORA_YES_WORDS)?, first(LORA_NO_WORDS)?))
}
