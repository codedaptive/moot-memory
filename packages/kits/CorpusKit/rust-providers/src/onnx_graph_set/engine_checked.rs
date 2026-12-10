//! `OnnxGraphSet::engine_checked`.

use corpus_kit::encoder::{ComputePlacement, EncoderError, PlacementUnit};
use ort::session::Session;

use crate::shape_ladder::InferenceShape;

use super::OnnxGraphSet;

impl OnnxGraphSet {
    /// `session`, created from `started` for `shape` on a list placed at
    /// `placement`, when it is not a Core ML engine session or the engine did
    /// not refuse its plan. A refused one is dropped and its compiled entry
    /// removed.
    pub(super) fn engine_checked(&self, shape: InferenceShape, placement: &ComputePlacement, session: Session,
                      started: std::time::Instant) -> Result<Session, EncoderError> {
        if placement.unit != PlacementUnit::NeuralEngine || placement.provider != "coreml" { return Ok(session); }
        let Some(evidence) = crate::engine_refusal::refusal_since(started) else { return Ok(session) };
        drop(session);
        let graph = self.maker.graph_path(shape);
        let removed = crate::engine_refusal::remove_cached_graph(&self.cache_dir, &graph)
            .unwrap_or_else(|error| { eprintln!("onnx_graph_set: the refused plan's cache entry was not removed: {error}"); 0 });
        Err(EncoderError::EngineRefused(format!(
            "the Neural Engine refused {} (transient; retry later): {evidence}; the plan was discarded and {removed} cache entries removed",
            graph.display())))
    }
}
