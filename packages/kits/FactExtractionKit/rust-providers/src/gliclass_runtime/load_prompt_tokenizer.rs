use super::PromptTokens;
use model_runtime_kit::RuntimeFailure;
use std::path::Path;
use tokenizers::Tokenizer;

pub fn load_prompt_tokenizer(path: &Path) -> Result<Tokenizer, RuntimeFailure> {
    load_prompt_tokenizer_and_tokens(path).map(|(tokenizer, _)| tokenizer)
}

pub(super) fn load_prompt_tokenizer_and_tokens(path: &Path) -> Result<(Tokenizer, PromptTokens), RuntimeFailure> {
    let mut tokenizer = Tokenizer::from_file(path).map_err(|_| RuntimeFailure::AssetMismatch)?;
    tokenizer.with_truncation(None).map_err(|_| RuntimeFailure::AssetMismatch)?;
    tokenizer.with_padding(None);
    let tokens = PromptTokens::read(&tokenizer)?;
    Ok((tokenizer, tokens))
}
