//! The selector's `tokenizer.json`, configured for scoring and the span split.
use tokenizers::Tokenizer;

/// The selector's `tokenizer.json` configured for scoring and for the span
/// split: no truncation (an overlong input is refused and split, never cut),
/// no tokenizer padding (scoring pads to the selected graph size), and literal special-token text is
/// ordinary text. The shipped `tokenizer.json` declares `[PAD]`, `[UNK]`,
/// `[CLS]`, `[SEP]` and `[MASK]` as special added tokens, and the crate would
/// otherwise turn those strings in the user's text into their special ids.
/// Swift `WordPieceTokenizer` has no added-token matching and reads them as
/// `[`, the word, `]`; Swift is primary, and honouring them would let user text
/// inject a `[SEP]` into the model input, so this port follows Swift. The
/// `[CLS]` / `[SEP]` the post-processor adds around the input are by id and
/// are unaffected.
pub(super) fn selector_tokenizer(mut tokenizer: Tokenizer) -> Result<Tokenizer, String> {
    tokenizer.with_truncation(None).map_err(|e| e.to_string())?;
    tokenizer.with_padding(None);
    tokenizer.set_encode_special_tokens(true);
    Ok(tokenizer)
}
