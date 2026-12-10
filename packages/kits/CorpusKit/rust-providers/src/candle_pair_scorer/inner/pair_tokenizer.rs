//! `pair_tokenizer`.

use std::path::Path;

use tokenizers::{PaddingParams, PaddingStrategy, Tokenizer, TruncationParams, TruncationStrategy};

/// `tokenizer.json` configured for pairs: longest-first truncation at
/// `max_sequence` (the reference `truncation="longest_first"`) and
/// pad-to-longest within a batch. The shipped file carries a fixed
/// padding block that would pad every pair to its own length; the
/// override replaces it.
///
/// Literal special-token text in the query or the span is ordinary text,
/// matching the Swift tokenizer (`[`, the word, `]`). Without this a query
/// or memory carrying the string `[SEP]` would inject a segment separator
/// into the pair. The `[CLS] q [SEP] s [SEP]` frame the post-processor adds
/// is by id and is unaffected.
pub fn pair_tokenizer(model_dir: &Path, max_sequence: usize) -> Result<Tokenizer, String> {
    let tokenizer_path = model_dir.join("tokenizer.json");
    let mut tokenizer = Tokenizer::from_file(&tokenizer_path)
        .map_err(|e| format!("loading {}: {e}", tokenizer_path.display()))?;
    tokenizer
        .with_truncation(Some(TruncationParams {
            max_length: max_sequence,
            strategy: TruncationStrategy::LongestFirst,
            ..Default::default()
        }))
        .map_err(|e| format!("configuring truncation: {e}"))?;
    tokenizer.with_padding(Some(PaddingParams {
        strategy: PaddingStrategy::BatchLongest,
        ..Default::default()
    }));
    tokenizer.set_encode_special_tokens(true);
    Ok(tokenizer)
}
