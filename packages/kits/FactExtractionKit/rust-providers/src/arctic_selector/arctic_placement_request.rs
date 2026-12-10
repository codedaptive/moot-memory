//! The form name and preferred compute unit an Arctic load records.
use super::ARCTIC_MEMBER_ARCHITECTURE;

/// The form name and the preferred compute unit an Arctic load records,
/// Swift's (`ArcticGraphForm.unit`): a finder member the Neural Engine, the
/// standalone selector the GPU. The Rust graphs load on the CPU only, so the
/// placement shows the gap below either.
pub(super) fn arctic_placement_request(architecture: &str) -> (&'static str, model_runtime_kit::ModelComputeUnit) {
    if architecture == ARCTIC_MEMBER_ARCHITECTURE {
        ("finder member", model_runtime_kit::ModelComputeUnit::NeuralEngine)
    } else {
        ("selector", model_runtime_kit::ModelComputeUnit::Gpu)
    }
}
