use model_runtime_kit::ModelPackageDescriptor;

use crate::arctic_selector::ARCTIC_MEMBER_ARCHITECTURE;
use crate::fact_judge_runtime::BACKEND_ABI;
use crate::gliclass_member::MEMBER_MANIFEST;

/// Whether this kit's registration loads `descriptor` (see
/// `fact_extraction_host_registration`).
pub(super) fn serves(descriptor: &ModelPackageDescriptor) -> bool {
    descriptor.backend_abi == BACKEND_ABI
        || matches!(descriptor.architecture.as_str(), ARCTIC_MEMBER_ARCHITECTURE | "arctic-cls-multihead-v1")
        || (descriptor.architecture == "gliclass-candle"
            && descriptor.assets.iter().any(|asset| asset.name == MEMBER_MANIFEST))
}
