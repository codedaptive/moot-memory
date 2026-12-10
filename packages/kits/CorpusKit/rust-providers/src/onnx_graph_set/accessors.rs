//! `OnnxGraphSet`'s reads: its ladder, its placement and whether a GPU list is barred.

use corpus_kit::encoder::ComputePlacement;

use crate::shape_ladder::ShapeLadder;

use super::engine_rule::gpu_list_barred;
use super::OnnxGraphSet;

impl OnnxGraphSet {
    /// Whether `placement`'s list is a GPU list this set may not load
    /// (`gpu_list_barred` with this process's refusal note).
    pub(super) fn gpu_barred(&self, placement: &ComputePlacement) -> bool {
        gpu_list_barred(placement.unit, self.refusal_rule, model_runtime_kit::process_policy::engine_refused_in_process())
    }

    /// The shapes the asset carries.
    pub fn ladder(&self) -> &ShapeLadder {
        &self.ladder
    }

    /// Where the sessions run.
    pub fn placement(&self) -> ComputePlacement {
        self.lock().placement.clone()
    }
}
