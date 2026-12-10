//! `PairScorerFactory::load_runtime`: the ONNX Runtime and candle loads.

use std::path::Path;

use corpus_kit::encoder::{CrossEncoderProfile, EncoderError, EncoderRuntime, PairScorer, PlacementUnit};

use super::PairScorerFactory;

impl PairScorerFactory {
    /// Build on `runtime` (RUST_ONNX_ENCODER_SPEC Part 3): ONNX Runtime
    /// over the fixed-shape export, or candle over the Hugging Face triple.
    /// No fallback between them. ONNX Runtime honours `unit`; candle runs on
    /// the CPU and reports any other request as a fallback.
    pub(super) fn load_runtime(
        profile: &CrossEncoderProfile,
        model_dir: &Path,
        batch_size: usize,
        runtime: EncoderRuntime,
        allocation: Option<crate::runtime_accounting::RuntimeModelAllocationLease>,
        unit: PlacementUnit,
    ) -> Result<Box<dyn PairScorer>, EncoderError> {
        match runtime {
            EncoderRuntime::Onnx => Self::load_onnx(profile, model_dir, batch_size, allocation, unit),
            EncoderRuntime::Candle => Self::load_candle(profile, model_dir, batch_size, allocation, unit),
        }
    }

    /// Wrap `inference` as the scorer for `profile`, accounted when asked.
    fn finish(
        profile: &CrossEncoderProfile,
        inference: Box<dyn corpus_kit::encoder::PairInference>,
        batch_size: usize,
        allocation: Option<crate::runtime_accounting::RuntimeModelAllocationLease>,
    ) -> Result<Box<dyn PairScorer>, EncoderError> {
        use corpus_kit::encoder::ProviderPairScorer;

        use crate::runtime_accounting::RuntimeAccountedPairScorer;

        let scorer: Box<dyn PairScorer> = Box::new(ProviderPairScorer::new(profile.clone(), inference, batch_size));
        Ok(match allocation {
            Some(allocation) => Box::new(RuntimeAccountedPairScorer::new(scorer, allocation)),
            None => scorer,
        })
    }

    /// ONNX Runtime: the fp16 fixed-shape graphs under
    /// `<model_dir>/<artifact>/` with the pair tokenizer over `vocab.txt`.
    #[cfg(feature = "onnx")]
    fn load_onnx(
        profile: &CrossEncoderProfile,
        model_dir: &Path,
        batch_size: usize,
        allocation: Option<crate::runtime_accounting::RuntimeModelAllocationLease>,
        unit: PlacementUnit,
    ) -> Result<Box<dyn PairScorer>, EncoderError> {
        let inference = crate::onnx_pair_inference::OnnxPairInference::load(profile, model_dir, unit)?;
        Self::finish(profile, Box::new(inference), batch_size, allocation)
    }

    /// This build carries no ONNX Runtime seam.
    #[cfg(not(feature = "onnx"))]
    fn load_onnx(
        profile: &CrossEncoderProfile,
        _model_dir: &Path,
        _batch_size: usize,
        _allocation: Option<crate::runtime_accounting::RuntimeModelAllocationLease>,
        _unit: PlacementUnit,
    ) -> Result<Box<dyn PairScorer>, EncoderError> {
        Err(EncoderError::ModelUnavailable(format!(
            "{}: this build carries no ONNX Runtime seam (onnx feature off)",
            profile.model_id
        )))
    }

    /// Candle runtime: the BERT sequence classifier loaded from the
    /// `config.json` + `tokenizer.json` + `model.safetensors` triple.
    #[cfg(feature = "candle")]
    fn load_candle(
        profile: &CrossEncoderProfile,
        model_dir: &Path,
        batch_size: usize,
        allocation: Option<crate::runtime_accounting::RuntimeModelAllocationLease>,
        unit: PlacementUnit,
    ) -> Result<Box<dyn PairScorer>, EncoderError> {
        use crate::candle_pair_scorer::CandlePairScorer;

        if !CandlePairScorer::assets_present(model_dir) {
            return Err(EncoderError::ModelUnavailable(format!(
                "{}: missing one of config.json / tokenizer.json / model.safetensors",
                model_dir.display()
            )));
        }
        let scorer = CandlePairScorer::load(model_dir, profile.max_sequence)
            .map_err(EncoderError::LoadFailed)?;
        let inference = crate::candle_placement::pair_on_cpu(Box::new(scorer), unit);
        Self::finish(profile, inference, batch_size, allocation)
    }

    /// This build carries no candle runtime: the hash check in
    /// `make_with_accounting` still ran, so a wrong vocabulary is reported
    /// before the missing runtime.
    #[cfg(not(feature = "candle"))]
    fn load_candle(
        profile: &CrossEncoderProfile,
        _model_dir: &Path,
        _batch_size: usize,
        _allocation: Option<crate::runtime_accounting::RuntimeModelAllocationLease>,
        _unit: PlacementUnit,
    ) -> Result<Box<dyn PairScorer>, EncoderError> {
        Err(EncoderError::ModelUnavailable(format!(
            "{}: this build carries no candle runtime (candle feature off)",
            profile.model_id
        )))
    }
}
