use super::FileSet;

/// The files the candle provider loads.
pub(super) const CANDLE_SET: FileSet = FileSet {
    files: &[
        "config.json",
        "tokenizer.json",
        "model.safetensors",
        "vocab.txt",
    ],
    graph_dir: None,
};
