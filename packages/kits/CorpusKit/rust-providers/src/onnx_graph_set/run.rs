//! `OnnxGraphSet::run`.

use corpus_kit::encoder::EncoderError;

use crate::shape_ladder::InferenceShape;

use super::OnnxGraphSet;

impl OnnxGraphSet {
    /// Run the graph for `shape` on `inputs` and hand the outputs to `read`.
    /// A dead set is `ModelDead` at once, nothing else touched. Before the run
    /// the engine is re-attempted when due (`reattempt_engine`; one that meets
    /// the set dead installs nothing, and the run's own bounded calls are then
    /// `ModelDead`); the shape's session is created on first
    /// use (`session`). The run is one bounded
    /// call (`OnnxCallGate::run`) that holds only that session's own mutex: a
    /// runtime error is `InferenceFailed` and marks the set dead; an overrun
    /// marks it dead and is `DeadlineExceeded`. `read`'s own error (a wrong
    /// shape, not fp16, a non-finite value) is the call's result and marks
    /// nothing.
    pub fn run<T: Send + 'static>(
        &self,
        shape: InferenceShape,
        inputs: Vec<(std::borrow::Cow<'static, str>, ort::session::SessionInputValue<'static>)>,
        read: impl FnOnce(&ort::session::SessionOutputs<'_>) -> Result<T, EncoderError> + Send + 'static,
    ) -> Result<T, EncoderError> {
        if !self.ladder.shapes().contains(&shape) {
            return Err(EncoderError::InferenceFailed(format!("{}: the asset has no {shape} graph", self.maker.artifact())));
        }
        if let Some(reason) = self.gate.dead_reason() {
            return Err(EncoderError::ModelDead(reason));
        }
        self.reattempt_engine();
        let session = self.session(shape)?;
        let model = self.gate.model().to_string();
        self.gate.run("prediction", move || {
            let mut session = session.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
            let outputs = session
                .run(inputs)
                .map_err(|e| EncoderError::InferenceFailed(format!("{model}: prediction: {e}")))?;
            Ok(read(&outputs))
        })?
    }
}
