//! Encoder model directory resolution.
//!
//! Locates the model directory for a given model ID, verifying vocab.txt
//! sha256 as the integrity sentinel. The callers of `model_dir_for` (the
//! GeniusLocusKit span-encoder activation and cross-encoder lifecycle, the
//! span-encode backfill) treat `None` as model unavailable: the span lane or
//! the cross-encoder rerank is off, with no error surfaced to the caller.
//!
//! # Search order (CORPUSKIT_INTERFACE.md § 7.5)
//!
//! 1. `<data_dir>/models/<model_id>/` — the configured directory
//! 2. the installed share, `<install dir>/../share/mootx01/models/<model_id>/`,
//!    from `moot_product_identity::installed_share` (the one resolver every
//!    model lookup uses; an executable inside a `.app` bundle belongs to the
//!    directory holding the bundle)
//!
//! Slot 2 is where the release tarball (built with `fetch-release.sh linux`)
//! and the installers place a model's files, one complete set per runtime:
//! the candle set (`config.json`, `tokenizer.json`, `model.safetensors`,
//! `vocab.txt`) or the ONNX Runtime set (`vocab.txt` and the graph directory
//! `<artifact>/`). A slot passes with either set; the factory picks the runtime.
//! On development runs the binary lives beside the repo; the installed share
//! will typically not exist and the function returns None unless the caller's
//! `data_dir` holds a prepared directory.
//!
//! # Integrity check
//!
//! For each found directory, `vocab.txt` sha256 is verified against the
//! hardcoded `known_tokenizer_hashes` table. A mismatch logs one line to
//! stderr and returns None so a stale or tampered vocab does not silently
//! produce wrong vectors. The weights, candle's `model.safetensors` and the
//! ONNX graphs under `<artifact>/`, are NOT re-hashed at resolve time (sealed
//! by the build pipeline; 90 MB would add ~20 ms).

mod candle_set;
mod cross_encoder_model_id;
mod file_set;
mod file_sets;
mod known_tokenizer_hashes;
mod model_dir_for;
mod onnx_artifacts;
mod verified;

use candle_set::CANDLE_SET;
use file_set::FileSet;
use file_sets::file_sets;
use onnx_artifacts::{ARCTIC_ONNX_ARTIFACT, CROSS_ENCODER_ONNX_ARTIFACT};

pub use cross_encoder_model_id::CROSS_ENCODER_MODEL_ID;
pub use model_dir_for::model_dir_for;

#[cfg(test)]
mod onnx_set_tests;
#[cfg(test)]
mod slot_tests;
#[cfg(test)]
mod test_support;
