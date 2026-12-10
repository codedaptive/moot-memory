//! `encode_pair`.

use tokenizers::Tokenizer;

/// Token ids and segment ids of one (query, span) pair.
pub fn encode_pair(tokenizer: &Tokenizer, query: &str, span: &str) -> Result<(Vec<u32>, Vec<u32>), String> {
    let encoding = tokenizer
        .encode((query, span), true)
        .map_err(|e| format!("tokenizing pair: {e}"))?;
    Ok((encoding.get_ids().to_vec(), encoding.get_type_ids().to_vec()))
}
