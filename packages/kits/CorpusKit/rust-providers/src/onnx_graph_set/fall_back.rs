//! `OnnxGraphSet::fall_back`.

use corpus_kit::encoder::{ComputePlacement, EncoderError, PlacementUnit};

use crate::fall_back_moving::Moving;

use super::{noted_if_waiting, OnnxGraphSet, ProbeLoad};

impl OnnxGraphSet {
    /// Move the set off the engine after a refused plan met at `generation`:
    /// the lists after the engine's (`choose_providers` for the GPU, each a
    /// bounded fall-back load: an overrun marks the set dead), reported as the
    /// fallback with `reason`; the engine sessions are dropped first and the
    /// re-attempt clock starts. When another caller already moved the set on
    /// from `generation`, nothing is done. Under the `Wait` rule the refusal is
    /// returned as `EngineRefused` and the set stays on the engine: nothing is
    /// loaded on the GPU in this process.
    ///
    /// The walk is one bounded load per list plus the CPU; an overrun ends the
    /// walk, and a set dead before any of its loads (a concurrent run overran)
    /// ends it with `ModelDead`, which is returned once the watch has ended,
    /// with nothing installed. The caller whose lookup met the refusal is held for all of its
    /// attempts. While it runs (outside the lock) the set's
    /// `fall_back` watch is moving: a concurrent lookup waits for the walk to
    /// end, whatever its result, for at most its own lookup bound, so no engine
    /// session is created or kept after the clear; a concurrent refusal met at
    /// the old generation starts no second fall-back. The watch ends under the
    /// same lock that installs the result, or, if the walk panics, when its
    /// guard drops.
    pub(super) fn fall_back(&self, reason: String, generation: u64) -> Result<(), EncoderError> {
        if noted_if_waiting(self.refusal_rule) {
            return Err(EncoderError::EngineRefused(reason));
        }
        {
            let mut state = self.lock();
            if state.generation != generation { return Ok(()); }
            state.sessions.clear();
            state.generation += 1;
            state.fall_back.begin();
        }
        let moving = Moving::new(&self.state);
        let loaded = self.choose_providers(PlacementUnit::Gpu, ProbeLoad::FallBack);
        let mut state = self.lock();
        moving.end(&mut state);
        let mut loaded = loaded?;
        // The engine's refusal first; when the GPU refused too (the set is on the CPU), its reason follows.
        let reason = match &loaded.placement.fallback_reason {
            Some(gpu) => format!("{reason}; then {gpu}"),
            None => reason,
        };
        loaded.placement = ComputePlacement::fallback(loaded.placement.unit, loaded.placement.provider.clone(), reason);
        self.install(&mut state, loaded);
        state.last_reattempt = Some(crate::reattempt_clock::now());
        Ok(())
    }
}
