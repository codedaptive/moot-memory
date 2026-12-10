use super::errors::failed;
use fact_extraction_kit::FactExtractionError;
use tokenizers::Tokenizer;

pub(super) fn encode(tokenizer: &Tokenizer, text: &str) -> Result<Vec<u32>, FactExtractionError> {
    Ok(tokenizer.encode(text, false).map_err(failed)?.get_ids().to_vec())
}
