//! `REQUIRED_FILES`.

/// The three files the runtime loads; `vocab.txt` is hashed by the
/// factory but not read here.
pub const REQUIRED_FILES: [&str; 3] = ["config.json", "tokenizer.json", "model.safetensors"];
