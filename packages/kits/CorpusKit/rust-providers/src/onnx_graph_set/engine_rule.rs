//! The engine rule's two checks: whether a GPU list is barred, and the
//! process-wide note of a refusal under `Wait`.

use corpus_kit::encoder::PlacementUnit;
use model_runtime_kit::process_policy::EngineRefusalRule;

/// Whether a list on `unit` is barred: a GPU list under `Wait` once the engine
/// has refused a model in this process (`refused_in_process`).
pub(super) fn gpu_list_barred(unit: PlacementUnit, rule: EngineRefusalRule, refused_in_process: bool) -> bool {
    unit == PlacementUnit::Gpu && rule == EngineRefusalRule::Wait && refused_in_process
}

/// Under `Wait`, note an engine refusal process-wide and say so (the caller
/// then ends its walk); under `FallBack`, false (the walk goes on).
pub(super) fn noted_if_waiting(rule: EngineRefusalRule) -> bool {
    if rule != EngineRefusalRule::Wait { return false; }
    model_runtime_kit::process_policy::note_engine_refusal();
    true
}
