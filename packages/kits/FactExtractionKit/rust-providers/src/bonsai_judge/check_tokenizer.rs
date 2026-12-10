use super::errors::invalid;
use fact_extraction_kit::FactExtractionError;
use std::path::Path;
use tokenizers::Tokenizer;

/// The Qwen3 tokenizer, encoding as the lab's `tok(text, add_special_tokens=False)`.
/// Refused as Swift's `NuExtractQwenTokenizer` refuses it: a file the crate
/// cannot read, a vocabulary or added-token id outside Int32, or two vocabulary
/// tokens sharing an id (the crate itself keeps the last of a shared id silently).
pub(super) fn load_tokenizer(path: &Path) -> Result<Tokenizer, FactExtractionError> {
    load_tokenizer_checked(path)
}

/// The tokenizer check alone, which a judge package runs when it is read (the
/// model loads on the judge's first call), so a package whose tokenizer is
/// refused is refused when read, as the Swift judge refuses it in its init.
pub(crate) fn check_tokenizer(path: &Path) -> Result<(), FactExtractionError> {
    load_tokenizer_checked(path).map(|_| ())
}

fn load_tokenizer_checked(path: &Path) -> Result<Tokenizer, FactExtractionError> {
    let refused = || invalid("the tokenizer is invalid");
    let tokenizer = Tokenizer::from_file(path).map_err(|_| refused())?;
    let vocab = tokenizer.get_vocab(false);
    let ids: std::collections::BTreeSet<u32> = vocab.values().copied().collect();
    if ids.len() != vocab.len() || ids.iter().chain(tokenizer.get_added_tokens_decoder().keys()).any(|&id| id > i32::MAX as u32) {
        return Err(refused());
    }
    Ok(tokenizer)
}
