//! `OnnxCallGate`'s bounded calls, its dead mark and its re-attempt mark.

use std::sync::Mutex;

use corpus_kit::encoder::EncoderError;

use crate::call_op::CallOp;
use crate::onnx_call_bounds::OnnxCallBounds;

use super::call::{call, settle, Outcome};
use super::{Marks, OnnxCallGate};

impl OnnxCallGate {
    pub fn new(model: String, bounds: OnnxCallBounds) -> Self {
        Self { model, bounds, marks: Mutex::new(Marks::default()) }
    }

    /// The model id the error texts name.
    pub(crate) fn model(&self) -> &str { &self.model }

    /// `None` while the set is live; the cause once it is dead.
    pub fn dead_reason(&self) -> Option<String> {
        self.marks.lock().unwrap_or_else(|p| p.into_inner()).dead.clone()
    }

    /// True once a re-attempt load overran; the set stays live but never re-attempts again.
    pub fn reattempts_ended(&self) -> bool {
        self.marks.lock().unwrap_or_else(|p| p.into_inner()).reattempts_ended
    }

    /// A run: `ModelDead` at once when dead (`op` never called, no bound
    /// armed); `op`'s error marks the set dead and is returned unchanged this
    /// once; an overrun of `bounds.run` marks it dead and is `DeadlineExceeded`.
    pub fn run<T: Send + 'static>(&self, step: &str, op: impl CallOp<T>) -> Result<T, EncoderError> {
        self.require_live()?;
        let outcome = call(&self.model, step, self.bounds.run, &self.bounds, op)?;
        if let Outcome::Answered(Err(error)) = &outcome {
            self.mark_dead(&format!("{step} threw an error"), Some(error));
        }
        settle(&self.model, step, self.bounds.run, outcome, |cause| self.mark_dead(&cause, None))
    }

    /// A shape's first session: `ModelDead` at once when dead; an overrun of
    /// `bounds.lookup` marks the set dead and is `DeadlineExceeded`; `op`'s
    /// error is returned unchanged and marks nothing.
    pub fn lookup<T: Send + 'static>(&self, step: &str, op: impl CallOp<T>) -> Result<T, EncoderError> {
        self.require_live()?;
        let outcome = call(&self.model, step, self.bounds.lookup, &self.bounds, op)?;
        settle(&self.model, step, self.bounds.lookup, outcome, |cause| self.mark_dead(&cause, None))
    }

    /// An engine re-attempt load: `ModelDead` at once when dead (`op` never
    /// called, no bound armed); an overrun of
    /// `bounds.load` ends re-attempts and is `DeadlineExceeded`; the set stays
    /// live. `op`'s error is returned unchanged.
    pub fn reattempt_load<T: Send + 'static>(&self, step: &str, op: impl CallOp<T>) -> Result<T, EncoderError> {
        self.require_live()?;
        let outcome = call(&self.model, step, self.bounds.load, &self.bounds, op)?;
        settle(&self.model, step, self.bounds.load, outcome, |_| {
            self.marks.lock().unwrap_or_else(|p| p.into_inner()).reattempts_ended = true;
        })
    }

    /// A fall-back load after a later shape's refused engine plan: `ModelDead`
    /// at once when dead (`op` never called, no bound armed), so no load
    /// starts beside a stuck call; the set's engine sessions are already
    /// dropped, so an overrun of `bounds.load` (the stuck load holding the
    /// device) marks the set dead and is `DeadlineExceeded`. `op`'s error is
    /// returned unchanged.
    pub fn fall_back_load<T: Send + 'static>(&self, step: &str, op: impl CallOp<T>) -> Result<T, EncoderError> {
        self.require_live()?;
        let outcome = call(&self.model, step, self.bounds.load, &self.bounds, op)?;
        settle(&self.model, step, self.bounds.load, outcome, |cause| self.mark_dead(&cause, None))
    }

    /// A first load, before any gate exists: an overrun of `bounds.load` is
    /// `DeadlineExceeded` naming `asset`; `op`'s error is returned unchanged.
    pub fn load<T: Send + 'static>(asset: &str, bounds: &OnnxCallBounds,
                                   op: impl CallOp<T>) -> Result<T, EncoderError> {
        let outcome = call(asset, "load", bounds.load, bounds, op)?;
        settle(asset, "load", bounds.load, outcome, |_| {})
    }

    /// The unit tests' way to mark a set dead without a bounded call (no
    /// thread): marks it dead with `cause`, as an overrun would.
    #[cfg(test)]
    pub(crate) fn mark_dead_for_test(&self, cause: &str) {
        self.mark_dead(cause, None)
    }

    fn require_live(&self) -> Result<(), EncoderError> {
        self.dead_reason().map_or(Ok(()), |reason| Err(EncoderError::ModelDead(reason)))
    }

    /// Marks the set dead once. The dead text names only the cause; a runtime
    /// error's own text is logged here and never put in it, so the dead error
    /// cannot read as an engine refusal.
    fn mark_dead(&self, cause: &str, error: Option<&EncoderError>) {
        let reason = format!("{}: dead since {cause}", self.model);
        {
            let mut marks = self.marks.lock().unwrap_or_else(|p| p.into_inner());
            if marks.dead.is_some() { return; }
            marks.dead = Some(reason.clone());
        }
        match error {
            Some(error) => eprintln!("onnx_call_gate: {reason}: {error}"),
            None => eprintln!("onnx_call_gate: {reason}"),
        }
    }
}
