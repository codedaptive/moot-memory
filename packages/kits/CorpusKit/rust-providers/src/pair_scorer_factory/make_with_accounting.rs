//! `PairScorerFactory::make_with_accounting`: the directory and vocabulary
//! checks every build runs.

use std::path::Path;

use corpus_kit::encoder::{CrossEncoderProfile, EncoderError, EncoderRuntime, PairScorer, PlacementUnit};

use crate::span_encoder_factory::{SpanEncoderFactory, VOCABULARY_FILE_NAME};

use super::PairScorerFactory;

impl PairScorerFactory {
    pub(super) fn make_with_accounting(
        profile: &CrossEncoderProfile,
        model_dir: &Path,
        batch_size: usize,
        runtime: EncoderRuntime,
        accounting: Option<&crate::runtime_accounting::RuntimeModelAccountingContext>,
        unit: PlacementUnit,
    ) -> Result<Box<dyn PairScorer>, EncoderError> {
        if !model_dir.is_dir() {
            return Err(EncoderError::ModelUnavailable(format!(
                "{}: no such directory",
                model_dir.display()
            )));
        }
        let vocab_path = model_dir.join(VOCABULARY_FILE_NAME);
        let vocab = std::fs::read(&vocab_path).map_err(|e| {
            EncoderError::ModelUnavailable(format!("{}: {e}", vocab_path.display()))
        })?;
        let actual = SpanEncoderFactory::hex_digest(&vocab);
        if actual != profile.tokenizer_hash {
            return Err(EncoderError::TokenizerMismatch {
                expected: profile.tokenizer_hash.clone(),
                actual,
            });
        }
// Charged before the model loads: a program the admission ledger refuses
// is never loaded. The lease releases itself if the load below fails.
        let allocation = accounting.map(|context| context.reserve(&profile.model_id, model_dir)).transpose()?;
        Self::load_runtime(profile, model_dir, batch_size, runtime, allocation, unit)
    }
}
