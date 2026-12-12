//! `CandleGliclassScorer`: the Candle ModernBERT GLiClass graph as a window scorer.
use super::gliclass_model::GliclassModel;
use super::GliclassRuntimeShape;
use candle_core::Device;

/// The Candle ModernBERT GLiClass graph as a window scorer.
pub(super) struct CandleGliclassScorer {
    pub(super) model: GliclassModel,
    pub(super) device: Device,
    pub(super) shape: GliclassRuntimeShape,
    pub(super) text_features: bool,
}
