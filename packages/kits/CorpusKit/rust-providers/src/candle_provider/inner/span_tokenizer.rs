//! `span_tokenizer`.

use std::path::Path;

use tokenizers::{PaddingParams, PaddingStrategy, Tokenizer, TruncationParams};

/// The span encoder's `tokenizer.json`, configured for single texts.
///
/// CRITICAL: overrides the shipped file's FIXED-LENGTH-128 padding. See
/// the `candle_provider` module doc: without this override every encode pads to 128
/// and the unmasked mean pooling contaminates the result with ~100 PAD
/// embeddings (~0.04 shift per component). BatchLongest plus
/// attention-masked mean pooling is the correct approach, and the
/// golden-pin test guards this override. Truncation is at `max_tokens`.
///
/// Literal special-token text in the input is ordinary text. The shipped
/// file declares `[PAD]`, `[UNK]`, `[CLS]`, `[SEP]` and `[MASK]` as special
/// added tokens, and the crate would otherwise turn those strings in a
/// memory's text into their special ids. The port reads them as `[`, the
/// word, `]`, to match the Swift tokenizer (no added-token matching).
/// The `[CLS]` / `[SEP]` that the post-processor adds around the input are
/// by id and are unaffected.
/// Pinned by `Tests/Conformance/wordpiece_reference_v1.json`.
pub fn span_tokenizer(model_dir: &Path, max_tokens: usize) -> Result<Tokenizer, String> {
    let tokenizer_path = model_dir.join("tokenizer.json");
    let mut tokenizer = Tokenizer::from_file(&tokenizer_path)
        .map_err(|e| format!("loading {}: {e}", tokenizer_path.display()))?;
    tokenizer
        .with_truncation(Some(TruncationParams {
            max_length: max_tokens,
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
