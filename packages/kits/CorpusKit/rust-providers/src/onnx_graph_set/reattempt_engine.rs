//! `OnnxGraphSet::reattempt_engine`.

use corpus_kit::encoder::PlacementUnit;

use super::providers_for::providers_for;
use super::{creation_text, noted_if_waiting, Loaded, OnnxGraphSet};

impl OnnxGraphSet {
    /// Load the engine list again when one is due (`reattempt_start` on
    /// `reattempt_clock`: the set asked for the engine, is on a fallback, its
    /// re-attempts have not ended, and the last re-attempt is
    /// `REATTEMPT_SECONDS` old or more). The decision sets the clock under the
    /// lock, so a concurrent caller does not start a second. A dead set's
    /// re-attempt does nothing: no error, no load, no clock set. Each engine
    /// list is one bounded re-attempt load (`reattempt_lists`): a clean engine
    /// session replaces the fallback's providers and sessions; a failed or
    /// refused one keeps the fallback, its reason updated (a refusal under
    /// `Wait` is noted process-wide); an overrun ends re-attempts for good, the
    /// set stays where it is with the overrun as its reason, and no later list
    /// is tried. A load that meets the set dead, or finishes after a
    /// concurrent run marked it dead, installs nothing and leaves the
    /// placement, sessions and re-attempt mark as they are (S-659); the next
    /// run is `ModelDead`.
    pub(super) fn reattempt_engine(&self) {
        if !self.reattempt_start(crate::reattempt_clock::now) { return; }
        let probe = self.ladder.smallest();
        let lists = providers_for(PlacementUnit::NeuralEngine, &self.cache_dir)
            .into_iter().filter(|(_, placement)| placement.unit == PlacementUnit::NeuralEngine);
        self.reattempt_lists(lists, |providers, placement| {
            let started = std::time::Instant::now();
            let creation = self.maker.creation(probe, providers);
            creation_text(self.gate.reattempt_load("load on neural-engine", creation)).map(|created| {
                created.and_then(|session| self.engine_checked(probe, placement, session, started).map_err(|refused| {
                    noted_if_waiting(self.refusal_rule);
                    refused.to_string()
                }))
            })
        }, |state, providers, placement, session| self.install(state, Loaded { providers, placement, session }));
    }
}
