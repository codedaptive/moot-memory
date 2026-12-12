//! `GliclassModel::forward`: one window through the graph to its label logits.
use super::gliclass_model::{GliclassModel, GliclassScorer};
use super::inference_failure;
use super::projector::Projector;
use candle_core::{IndexOp, Tensor, D};
use model_runtime_kit::RuntimeFailure;
use std::sync::atomic::{AtomicBool, Ordering};

impl GliclassModel {
    pub(super) fn forward(
        &self,
        ids: &Tensor,
        attention: &Tensor,
        segments: &Tensor,
        pool: &Tensor,
        text_mask: Option<&Tensor>,
        cancelled: &AtomicBool,
    ) -> Result<Tensor, RuntimeFailure> {
        let (_, seq_len) = ids.dims2().map_err(inference_failure)?;
        if seq_len > self.max_positions || cancelled.load(Ordering::Acquire) {
            return Err(if cancelled.load(Ordering::Acquire) {
                RuntimeFailure::Cancelled
            } else {
                RuntimeFailure::ResourceDenied
            });
        }
        let mut hidden = ids
            .apply(&self.token_embeddings)
            .and_then(|tokens| {
                if let Some(embedding)=&self.segment_embeddings {segments.apply(embedding).and_then(|segment|tokens.broadcast_add(&segment))}else{Ok(tokens)}
            })
            .and_then(|embedded| embedded.apply(&self.embedding_norm))
            .map_err(inference_failure)?;
        for (index, layer) in self.layers.iter().enumerate() {
            if cancelled.load(Ordering::Acquire) {
                return Err(RuntimeFailure::Cancelled);
            }
            let full_attention = index % 3 == 0;
            let theta = if full_attention {
                self.global_theta
            } else {
                self.local_theta
            };
            hidden = layer
                .forward(
                    &hidden,
                    attention,
                    seq_len,
                    self.heads,
                    theta,
                    if full_attention {
                        None
                    } else {
                        Some(self.local_radius)
                    },
                    self.norm_eps,
                )
                .map_err(inference_failure)?;
        }
        let hidden = hidden
            .apply(&self.final_norm)
            .map_err(inference_failure)?;
        let classes = pool
            .matmul(&hidden)
            .and_then(|pooled| project(&self.classes_projector, &pooled))
            .map_err(inference_failure)?;
        if let GliclassScorer::CrossAttn(head) = &self.scorer {
            let text_mask = text_mask.ok_or(RuntimeFailure::InferenceFailed)?;
            return project(&self.text_projector, &hidden)
                .and_then(|text| head.forward(&text, &classes, text_mask))
                .map_err(inference_failure);
        }
        self.pooled_text_logits(&hidden, &classes).map_err(inference_failure)
    }

    fn pooled_text_logits(&self, hidden: &Tensor, classes: &Tensor) -> candle_core::Result<Tensor> {
        let text = project(&self.text_projector, &hidden.i((.., 0, ..))?)?
            .unsqueeze(1)?
            .broadcast_as(classes.shape())?;
        match &self.scorer {
            GliclassScorer::Mlp(first, second, last) => Tensor::cat(&[&text, classes], D::Minus1)?
                .apply(first)?
                .relu()?
                .apply(second)?
                .relu()?
                .apply(last)?
                .squeeze(2)?
                .squeeze(0),
            _ => (text * classes)?.sum(D::Minus1)?.squeeze(0),
        }
    }
}

fn project(projector: &Projector, rows: &Tensor) -> candle_core::Result<Tensor> {
    rows.apply(&projector.linear_1)?.gelu_erf()?.apply(&projector.linear_2)
}
