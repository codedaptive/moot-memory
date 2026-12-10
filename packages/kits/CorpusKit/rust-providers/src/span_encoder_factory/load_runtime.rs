//! `SpanEncoderFactory::load_runtime`: the ONNX Runtime and candle loads.

use std::path::Path;

use corpus_kit::encoder::{EncoderError, EncoderModelSpec, EncoderRuntime, PlacementUnit, SpanEncoder};

use super::SpanEncoderFactory;

impl SpanEncoderFactory {
    /// Build on `runtime` (RUST_ONNX_ENCODER_SPEC Part 3): ONNX Runtime
    /// over the fixed-shape export, or candle over the Hugging Face triple.
    /// No fallback between them: a runtime this build does not carry, or
    /// one whose library or asset is missing, is `ModelUnavailable` with the
    /// reason, and the lane stays off. ONNX Runtime honours `unit`; candle
    /// runs on the CPU and reports any other request as a fallback.
    pub(super) fn load_runtime(
        spec: &EncoderModelSpec,
        model_dir: &Path,
        batch_size: usize,
        threads: usize,
        runtime: EncoderRuntime,
        allocation: Option<crate::runtime_accounting::RuntimeModelAllocationLease>,
        unit: PlacementUnit,
    ) -> Result<Box<dyn SpanEncoder>, EncoderError> {
        match runtime {
            EncoderRuntime::Onnx => Self::load_onnx(spec, model_dir, batch_size, threads, allocation, unit),
            EncoderRuntime::Candle => Self::load_candle(spec, model_dir, batch_size, threads, allocation, unit),
        }
    }

    /// Wrap `inference` as the encoder for `spec`, accounted when asked.
    fn finish(
        spec: &EncoderModelSpec,
        inference: Box<dyn corpus_kit::encoder::SpanInference>,
        batch_size: usize,
        threads: usize,
        allocation: Option<crate::runtime_accounting::RuntimeModelAllocationLease>,
    ) -> Result<Box<dyn SpanEncoder>, EncoderError> {
        use corpus_kit::encoder::ProviderSpanEncoder;

        use crate::runtime_accounting::RuntimeAccountedSpanEncoder;

        let encoder: Box<dyn SpanEncoder> =
            Box::new(ProviderSpanEncoder::new(spec.clone(), inference, batch_size).with_threads(threads));
        Ok(match allocation {
            Some(allocation) => Box::new(RuntimeAccountedSpanEncoder::new(encoder, allocation)),
            None => encoder,
        })
    }

    /// ONNX Runtime: the fp16 fixed-shape graphs under
    /// `<model_dir>/<artifact>/` with the tokenizer over `vocab.txt`.
    #[cfg(feature = "onnx")]
    fn load_onnx(
        spec: &EncoderModelSpec,
        model_dir: &Path,
        batch_size: usize,
        threads: usize,
        allocation: Option<crate::runtime_accounting::RuntimeModelAllocationLease>,
        unit: PlacementUnit,
    ) -> Result<Box<dyn SpanEncoder>, EncoderError> {
        let inference = crate::onnx_span_inference::OnnxSpanInference::load(spec, model_dir, unit)?;
        Self::finish(spec, Box::new(inference), batch_size, threads, allocation)
    }

    /// This build carries no ONNX Runtime seam.
    #[cfg(not(feature = "onnx"))]
    fn load_onnx(
        spec: &EncoderModelSpec,
        _model_dir: &Path,
        _batch_size: usize,
        _threads: usize,
        _allocation: Option<crate::runtime_accounting::RuntimeModelAllocationLease>,
        _unit: PlacementUnit,
    ) -> Result<Box<dyn SpanEncoder>, EncoderError> {
        Err(EncoderError::ModelUnavailable(format!(
            "{}: this build carries no ONNX Runtime seam (onnx feature off)",
            spec.model_id
        )))
    }

    /// Candle runtime: a BERT-family encoder loaded from the
    /// `config.json` + `tokenizer.json` + `model.safetensors` triple, pooled
    /// per `spec.pooling` (CLS for Arctic embed, mean for MiniLM) and
    /// truncated at `spec.max_sequence`.
    #[cfg(feature = "candle")]
    fn load_candle(
        spec: &EncoderModelSpec,
        model_dir: &Path,
        batch_size: usize,
        threads: usize,
        allocation: Option<crate::runtime_accounting::RuntimeModelAllocationLease>,
        unit: PlacementUnit,
    ) -> Result<Box<dyn SpanEncoder>, EncoderError> {
        use crate::candle_provider::{CandleNLProvider, CANDLE_NL_DIMENSION};

        if spec.dim != CANDLE_NL_DIMENSION {
            return Err(EncoderError::LoadFailed(format!(
                "{}: candle runtime produces dim {CANDLE_NL_DIMENSION}, spec dim {}",
                spec.model_id, spec.dim
            )));
        }
        let provider = CandleNLProvider::load_with_max_tokens_and_pooling(
            model_dir,
            spec.max_sequence,
            spec.pooling,
        )
        .map_err(EncoderError::LoadFailed)?;
        let inference = crate::candle_placement::span_on_cpu(Box::new(provider), unit);
        Self::finish(spec, inference, batch_size, threads, allocation)
    }

    /// This build carries no candle runtime: the hash check in
    /// `make_with_accounting` still ran, so a wrong vocabulary is reported
    /// before the missing runtime.
    #[cfg(not(feature = "candle"))]
    fn load_candle(
        spec: &EncoderModelSpec,
        _model_dir: &Path,
        _batch_size: usize,
        _threads: usize,
        _allocation: Option<crate::runtime_accounting::RuntimeModelAllocationLease>,
        _unit: PlacementUnit,
    ) -> Result<Box<dyn SpanEncoder>, EncoderError> {
        Err(EncoderError::ModelUnavailable(format!(
            "{}: this build carries no candle runtime (candle feature off)",
            spec.model_id
        )))
    }
}
