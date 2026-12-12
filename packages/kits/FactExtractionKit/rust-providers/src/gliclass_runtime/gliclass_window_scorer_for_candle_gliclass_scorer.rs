//! `CandleGliclassScorer` as a `GliclassWindowScorer`: one window through the graph.
use super::candle_gliclass_scorer::CandleGliclassScorer;
use super::{inference_failure, label_pool, GliclassWindow, GliclassWindowScorer};
use candle_core::Tensor;
use model_runtime_kit::RuntimeFailure;
use std::sync::atomic::{AtomicBool, Ordering};

impl GliclassWindowScorer for CandleGliclassScorer {
    fn logits(&mut self, window: &GliclassWindow, cancelled: &AtomicBool) -> Result<Vec<f32>, RuntimeFailure> {
        let valid_length = window.ids.len();
        let attention = vec![1u32; valid_length];
        let mut segment_ids = vec![0u32; valid_length];
        segment_ids[window.separator..].fill(1);
        let labels = window.label_spans.len();
        let pool = label_pool(window, self.shape.class_token_pooling, valid_length);
        if cancelled.load(Ordering::Acquire) {
            return Err(RuntimeFailure::Cancelled);
        }
        let input_ids = Tensor::from_vec(window.ids.clone(), (1, valid_length), &self.device)
            .map_err(inference_failure)?;
        let attention = Tensor::from_vec(attention, (1, valid_length), &self.device)
            .map_err(inference_failure)?;
        let segments = Tensor::from_vec(segment_ids, (1, valid_length), &self.device)
            .map_err(inference_failure)?;
        let pool = Tensor::from_vec(pool, (1, labels, valid_length), &self.device)
            .map_err(inference_failure)?;
        let text_mask = self
            .text_features
            .then(|| {
                let mut mask = vec![0u32; valid_length];
                mask[window.separator..].fill(1);
                Tensor::from_vec(mask, (1, valid_length), &self.device)
            })
            .transpose()
            .map_err(inference_failure)?;
        self.model
            .forward(&input_ids, &attention, &segments, &pool, text_mask.as_ref(), cancelled)?
            .flatten_all()
            .and_then(|value| value.to_vec1::<f32>())
            .map_err(inference_failure)
    }
}
