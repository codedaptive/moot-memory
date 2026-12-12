//! The Arctic finder member's Core AI form, refused in this port.
//! The member ships in two forms: the candle form (`model.safetensors`),
//! which this port loads, and the Core AI form (`selector.aimodel`), which
//! only the Swift port runs (its `CoreAIArcticSelectorFactory`).

use std::path::Path;

use model_runtime_kit::ModelPackageDescriptor;

/// Why a Core AI member folder does not load here. It names the form and
/// where it does run. It is private to this module: the host registration
/// discards it, so a registration caller sees only `UnsupportedPackage`.
pub(super) const CORE_AI_MEMBER_REFUSAL: &str =
    "arctic finder member is the Core AI form (selector.aimodel); this port does not run it (Swift on coreai only)";

/// `Err(CORE_AI_MEMBER_REFUSAL)` when the folder holding the descriptor's
/// `member_manifest.json` also holds `selector.aimodel` (a file or a
/// directory), checked before the candle loader reads the folder. A
/// descriptor with no member manifest is `Ok`: the Arctic load refuses that
/// as an asset mismatch.
pub(super) fn refuse_core_ai_member(descriptor: &ModelPackageDescriptor) -> Result<(), String> {
    let Some(manifest) = descriptor.assets.iter().find(|asset| asset.name == "member_manifest.json") else {
        return Ok(());
    };
    match Path::new(&manifest.path).parent() {
        Some(directory) if directory.join("selector.aimodel").exists() => Err(CORE_AI_MEMBER_REFUSAL.to_owned()),
        _ => Ok(()),
    }
}
