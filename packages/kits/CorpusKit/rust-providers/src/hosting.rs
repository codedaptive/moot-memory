//! CorpusKit's models under a `ModelHost` (model-runtime-kit): the loaders a
//! model host builds the span encoder and the pair scorer with, through this
//! crate's factories.

use std::path::PathBuf;
use std::sync::Arc;

use corpus_kit::encoder::{
    configured_encode_threads, ComputePlacement, CrossEncoderProfile, EncoderError, EncoderModelSpec, PairScorer,
    PlacementUnit, Pooling, SpanEncoder, DEFAULT_ENCODER_BATCH_SIZE, DEFAULT_PAIR_BATCH_SIZE,
};
use model_runtime_kit::{
    HostedPairScorer, HostedPlacement, HostedSpanEncoder, HostedTextKind, ModelComputeUnit, ModelHostError,
    PairScorerLoader, SpanEncoderLoader,
};

use crate::encoder_model_seed::EncoderModelSeed;
use crate::{PairScorerFactory, SpanEncoderFactory};

/// The span encoder a host knows: the bundled Arctic encoder.
pub const SPAN_ENCODER_MODEL_ID: &str = EncoderModelSeed::MODEL_ID;
/// The pair scorer a host knows: MiniLM.
pub const PAIR_SCORER_MODEL_ID: &str = crate::model_directory_resolver::CROSS_ENCODER_MODEL_ID;

/// The Arctic encoder's spec, from the bundled seed.
pub fn arctic_spec() -> EncoderModelSpec {
    EncoderModelSpec {
        model_id: EncoderModelSeed::MODEL_ID.into(),
        model_version: EncoderModelSeed::MODEL_VERSION.into(),
        dim: EncoderModelSeed::DIM,
        query_prefix: EncoderModelSeed::QUERY_PREFIX.into(),
        doc_prefix: EncoderModelSeed::DOC_PREFIX.into(),
        pooling: if EncoderModelSeed::POOLING == "cls" { Pooling::Cls } else { Pooling::Mean },
        tokenizer_hash: EncoderModelSeed::TOKENIZER_HASH.into(),
        window_words: EncoderModelSeed::WINDOW_WORDS,
        overlap_divisor: EncoderModelSeed::OVERLAP_DIVISOR,
        max_spans: EncoderModelSeed::MAX_SPANS,
        max_sequence: EncoderModelSeed::MAX_SEQUENCE,
    }
}

/// The Arctic encoder's loader over the model directory `directory`. An engine
/// refusal is `ModelHostError::EngineRefused`, so the host reports it waiting.
pub fn span_encoder_loader(directory: PathBuf) -> SpanEncoderLoader {
    Box::new(move |model, unit| {
        let encoder = SpanEncoderFactory::make_with_batch(&arctic_spec(), &directory, DEFAULT_ENCODER_BATCH_SIZE,
            configured_encode_threads(), placement_unit(unit)).map_err(|error| host_error(model, error))?;
        Ok(Arc::new(HostedEncoder { model: model.into(), encoder }) as Arc<dyn HostedSpanEncoder>)
    })
}

/// MiniLM's loader over the model directory `directory`.
pub fn pair_scorer_loader(directory: PathBuf) -> PairScorerLoader {
    Box::new(move |model, unit| {
        let scorer = PairScorerFactory::make_with_batch(&CrossEncoderProfile::minilm_l6(), &directory,
            DEFAULT_PAIR_BATCH_SIZE, placement_unit(unit)).map_err(|error| host_error(model, error))?;
        Ok(Arc::new(HostedScorer { model: model.into(), scorer }) as Arc<dyn HostedPairScorer>)
    })
}

fn placement_unit(unit: ModelComputeUnit) -> PlacementUnit {
    match unit {
        ModelComputeUnit::NeuralEngine => PlacementUnit::NeuralEngine,
        ModelComputeUnit::Gpu => PlacementUnit::Gpu,
        ModelComputeUnit::Cpu => PlacementUnit::Cpu,
    }
}

fn hosted(placement: Option<ComputePlacement>) -> Option<HostedPlacement> {
    placement.map(|placement| HostedPlacement {
        unit: match placement.unit {
            PlacementUnit::NeuralEngine => ModelComputeUnit::NeuralEngine,
            PlacementUnit::Gpu => ModelComputeUnit::Gpu,
            PlacementUnit::Cpu => ModelComputeUnit::Cpu,
        },
        fallback_reason: placement.fallback_reason,
    })
}

fn host_error(model: &str, error: EncoderError) -> ModelHostError {
    match error {
        EncoderError::EngineRefused(reason) => ModelHostError::EngineRefused { model: model.into(), reason },
        other => ModelHostError::Failed(other.to_string()),
    }
}

/// An encoder under the host; a run the engine refused (a shape first used
/// after the load) is the host's `EngineRefused`, so it waits.
struct HostedEncoder { model: String, encoder: Box<dyn SpanEncoder> }

impl HostedSpanEncoder for HostedEncoder {
    fn encode(&self, texts: &[String], kind: HostedTextKind) -> Result<Vec<Vec<f32>>, ModelHostError> {
        match kind {
            HostedTextKind::Span => {
                let spans: Vec<&str> = texts.iter().map(String::as_str).collect();
                self.encoder.encode_spans(&spans).map_err(|error| host_error(&self.model, error))
            }
            HostedTextKind::Query => texts.iter()
                .map(|text| self.encoder.encode_query(text).map_err(|error| host_error(&self.model, error))).collect(),
        }
    }

    fn hosted_placement(&self) -> Option<HostedPlacement> { hosted(self.encoder.compute_placement()) }
}

/// A scorer under the host; its refusals as for `HostedEncoder`.
struct HostedScorer { model: String, scorer: Box<dyn PairScorer> }

impl HostedPairScorer for HostedScorer {
    fn score(&self, query: &str, passages: &[String]) -> Result<Vec<f32>, ModelHostError> {
        let spans: Vec<&str> = passages.iter().map(String::as_str).collect();
        self.scorer.score(query, &spans).map_err(|error| host_error(&self.model, error))
    }

    fn hosted_placement(&self) -> Option<HostedPlacement> { hosted(self.scorer.compute_placement()) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn deadline_contract_host_errors_are_failed_not_refused() {
        for error in [
            EncoderError::DeadlineExceeded("transient Neural Engine refused".into()),
            EncoderError::ModelDead("transient Neural Engine refused".into()),
        ] {
            assert!(matches!(host_error("m", error), ModelHostError::Failed(_)));
        }
    }

    /// A model directory that does not exist is `off`, never waiting: only an
    /// engine refusal is waiting.
    #[test]
    fn a_missing_directory_is_a_failure_not_a_refusal() {
        let load = span_encoder_loader(PathBuf::from("/nonexistent/arctic-embed-s-w60"));
        assert!(matches!(load(SPAN_ENCODER_MODEL_ID, ModelComputeUnit::NeuralEngine), Err(ModelHostError::Failed(_))));
        assert!(matches!(host_error("m", EncoderError::EngineRefused("busy".into())),
            ModelHostError::EngineRefused { ref model, ref reason } if model == "m" && reason == "busy"));
        assert_eq!(arctic_spec().model_id, SPAN_ENCODER_MODEL_ID);
    }
}
