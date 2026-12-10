//! `OnnxGraphSet::reattempt_lists`.

use corpus_kit::encoder::{ComputePlacement, EncoderError};

use super::{GraphState, OnnxGraphSet};

impl OnnxGraphSet {
    /// Walk the engine re-attempt's provider `lists` in order, one `load`
    /// each. `load` answers the session (`Ok(Ok)`), a failure's text
    /// (`Ok(Err)`), an overrun (any `Err` but `ModelDead`) or `ModelDead`.
    /// `ModelDead` ends the walk at once with nothing changed. Otherwise,
    /// under the state lock: a set found dead installs nothing and leaves the
    /// placement as it is, whatever the load gave; a live set `install`s a
    /// session and ends the walk, or keeps its fallback with the failure's or
    /// overrun's text as its reason, and an overrun ends the walk.
    pub(super) fn reattempt_lists<P, S>(&self, lists: impl IntoIterator<Item = (P, ComputePlacement)>,
        mut load: impl FnMut(&P, &ComputePlacement) -> Result<Result<S, String>, EncoderError>,
        mut install: impl FnMut(&mut GraphState, P, ComputePlacement, S)) {
        for (list, placement) in lists {
            let (created, overran) = match load(&list, &placement) {
                Err(EncoderError::ModelDead(_)) => return,
                Err(overrun) => (Err(overrun.to_string()), true),
                Ok(created) => (created, false),
            };
            let mut state = self.lock();
            // S-659 (C-1): a load that finishes after a concurrent death installs nothing and leaves the placement.
            if self.gate.dead_reason().is_some() { return; }
            match created {
                Ok(session) => return install(&mut state, list, placement, session),
                Err(reason) => {
                    state.placement = ComputePlacement::fallback(state.placement.unit, state.placement.provider.clone(), reason);
                }
            }
            if overran { return; }
        }
    }
}

#[cfg(test)]
#[path = "onnx_graph_set_reattempt_lists_tests.rs"]
mod tests;
