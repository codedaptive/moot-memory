//! `OnnxGraphSet::session`.

use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Instant;

use corpus_kit::encoder::{EncoderError, PlacementUnit};
use ort::session::Session;

use crate::wait_for_move::wait_for_move;
use crate::shape_ladder::InferenceShape;
use super::{creation_text, noted_if_waiting, GraphState, OnnxGraphSet};

impl OnnxGraphSet {
    /// The session for `shape`: the kept one, or one created now with the
    /// set's current providers as a bounded lookup, outside the state lock.
    /// The engine check (its log read bounded by
    /// `engine_refusal::LOG_READ_SECONDS`) runs here after the creation. Under
    /// the `FallBack` rule a refused engine plan moves the set to its fallback
    /// (`fall_back`) and the lookup starts again there; under `Wait` the
    /// refusal is returned as `EngineRefused` and the set stays on the engine. A session created after the generation moved
    /// on is dropped and the lookup starts again; one another caller already
    /// kept is taken. While a fall-back is moving the set off the engine
    /// (`GraphState::fall_back`) the lookup waits for it, so no engine session
    /// is created from the providers it is replacing; it waits at most its
    /// lookup bound in all, then returns `DeadlineExceeded` and marks nothing.
    /// The caller whose own lookup met the refusal runs the fall-back itself
    /// and is held for its attempts, each bounded.
    pub(super) fn session(&self, shape: InferenceShape) -> Result<Arc<Mutex<Session>>, EncoderError> {
        let step = format!("entrypoint '{}' lookup", shape.entrypoint_name());
        let mut waited: Option<Instant> = None;
        loop {
            let (providers, placement, generation) = {
                let state = self.lock();
                // A fall-back in progress has dropped the engine sessions but not yet installed
                // its own: wait for it to end, for what is left of the lookup bound, and look again.
                // A walk is one bounded load per list plus the CPU, so it can outlast that bound.
                if state.fall_back.moving() {
                    self.wait_for_fall_back(state, &step, &mut waited)?;
                    continue;
                }
                if let Some(session) = state.sessions.get(&shape) { return Ok(Arc::clone(session)); }
                // A GPU set's next shape is a GPU load: barred after an engine refusal in this process under Wait.
                if self.gpu_barred(&state.placement) {
                    return Err(EncoderError::EngineRefused(model_runtime_kit::process_policy::GPU_LOAD_BARRED.into()));
                }
                (state.providers.clone(), state.placement.clone(), state.generation)
            };
            let started = Instant::now();
            let session = creation_text(self.gate.lookup(&step, self.maker.creation(shape, &providers)))?.map_err(|error| {
                let engine = placement.unit == PlacementUnit::NeuralEngine;
                if engine && model_runtime_kit::process_policy::is_coreml_contention(&error) && noted_if_waiting(self.refusal_rule) {
                    EncoderError::EngineRefused(error)
                } else {
                    EncoderError::LoadFailed(error)
                }
            })?;
            let session = match self.engine_checked(shape, &placement, session, started) {
                Ok(session) => session,
                Err(EncoderError::EngineRefused(reason)) => {
                    self.fall_back(reason, generation)?;
                    continue;
                }
                Err(other) => return Err(other),
            };
            let mut state = self.lock();
            if state.generation != generation { continue; }
            return Ok(Arc::clone(state.sessions.entry(shape).or_insert_with(|| Arc::new(Mutex::new(session)))));
        }
    }

    /// Release `state` and wait for the fall-back it shows moving. The first
    /// wait of a lookup (`waited` unset, and set now) is the whole lookup
    /// bound; a later one is what is left of it.
    fn wait_for_fall_back(&self, mut state: MutexGuard<'_, GraphState>, step: &str, waited: &mut Option<Instant>)
        -> Result<(), EncoderError> {
        let channel = state.fall_back.watch();
        drop(state);
        let remaining = match waited {
            None => {
                *waited = Some(Instant::now());
                self.bounds.lookup
            }
            Some(since) => self.bounds.lookup.saturating_sub(since.elapsed()),
        };
        wait_for_move(&self.bounds, self.bounds.lookup, remaining, self.gate.model(), step, channel)
    }
}
