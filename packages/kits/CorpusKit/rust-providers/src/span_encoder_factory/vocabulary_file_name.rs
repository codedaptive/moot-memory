//! `VOCABULARY_FILE_NAME`.

/// The vendored vocabulary file every model directory carries; its SHA-256
/// hex digest must equal `EncoderModelSpec::tokenizer_hash`. The candle
/// runtime tokenises from `tokenizer.json` in the same directory; the hash still
/// covers `vocab.txt`, so one registry row serves both.
pub const VOCABULARY_FILE_NAME: &str = "vocab.txt";
