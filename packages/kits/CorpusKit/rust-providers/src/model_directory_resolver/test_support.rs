//! The setup shared by the resolver's test files: the vendored vocabulary,
//! the fixture model directory and executable, and the scratch directory.

use std::fs;
use std::path::{Path, PathBuf};

use super::{file_sets, CANDLE_SET};

pub(super) const VENDORED_VOCAB: &[u8] =
    include_bytes!("../../../Tests/Fixtures/encoder-models/minilm-l6-v2-w60/vocab.txt");

/// Writes the candle set: the vendored vocabulary and placeholder files.
pub(super) fn write_model_directory(model_dir: &Path, model_id: &str) {
    assert!(file_sets(model_id).is_some(), "unknown model ID {model_id}");
    fs::create_dir_all(model_dir).unwrap();
    fs::write(model_dir.join("vocab.txt"), VENDORED_VOCAB).unwrap();
    for file in CANDLE_SET.files.iter().copied() {
        if file != "vocab.txt" {
            fs::write(model_dir.join(file), b"placeholder").unwrap();
        }
    }
}

/// A placeholder executable file at `path` (its directories created), so
/// the resolver resolves it as a real install would.
pub(super) fn fixture_executable(path: &Path) -> PathBuf {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, b"#!/bin/sh\n").unwrap();
    path.to_path_buf()
}

/// A fresh, uniquely named scratch directory per call, removed when the
/// returned guard drops. The test binary runs its cases in parallel inside
/// one process, so each case needs its own directory.
pub(super) fn tempdir() -> crate::test_scratch::ScratchDir {
    crate::test_scratch::ScratchDir::new("resolver")
}
