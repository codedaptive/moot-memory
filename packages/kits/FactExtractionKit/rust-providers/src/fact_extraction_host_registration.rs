//! This kit's loader in the mootai child (FACTEXTRACTIONKIT_SPEC § Models in
//! the mootai child): one ModelRuntimeKit registration for the packages this
//! kit owns, each load through ModelRuntimeKit's `backend_loader`, which
//! validates the assets first and reads the placement the load recorded on
//! its own thread. Swift twin: `FactExtractionHostRegistration`.

mod arctic_backend;
mod core_ai_member_refusal;
mod serves;
#[cfg(test)]
mod tests;

use std::path::Path;

use model_runtime_kit::mootai_wire::backend_loader;
use model_runtime_kit::{BackendRegistration, ModelPackageDescriptor, ModelRuntimeBackend, ModelRuntimeBackendFactory,
    RuntimeFailure};

use crate::arctic_selector::{CandleArcticSelector, ARCTIC_MEMBER_ARCHITECTURE};
use crate::fact_judge_admission::admit_judge;
use crate::fact_judge_runtime::BACKEND_ABI;
use crate::gliclass_runtime::GliclassRuntimeBackendFactory;
use arctic_backend::ArcticBackend;
use core_ai_member_refusal::refuse_core_ai_member;
use serves::serves;

/// The registration `fact-extraction-candle`. It matches a judge (backend ABI
/// `fact-judge-v1`), a finder's Arctic member (`arctic-finder-member-v1`), the
/// standalone Arctic selector (`arctic-cls-multihead-v1`) and a GLiClass
/// finder member (`gliclass-candle` listing `member_manifest.json`; a
/// GLiClass package without one matches no registration of this kit). A judge
/// is admitted from its own package (`admit_judge`); the selector is read
/// against the template library digest `library_digest` gives for its
/// descriptor (none is `UnsupportedPackage`); the Arctic models load from the
/// directory of their listed manifest, except a member folder holding the
/// Core AI form (`selector.aimodel`), which is refused as
/// `UnsupportedPackage` before the candle load (`refuse_core_ai_member`);
/// GLiClass through its factory.
pub fn fact_extraction_host_registration(
    library_digest: impl Fn(&ModelPackageDescriptor) -> Option<String> + Send + Sync + 'static,
) -> BackendRegistration {
    BackendRegistration {
        name: "fact-extraction-candle".into(),
        matches: Box::new(serves),
        load: backend_loader(move |descriptor, judge_template_sha256| {
            if descriptor.backend_abi == BACKEND_ABI { return admit_judge(descriptor, judge_template_sha256); }
            match descriptor.architecture.as_str() {
                ARCTIC_MEMBER_ARCHITECTURE => {
                    refuse_core_ai_member(descriptor).map_err(|_| RuntimeFailure::UnsupportedPackage)?;
                    arctic(descriptor, "member_manifest.json", CandleArcticSelector::load_member)
                }
                "arctic-cls-multihead-v1" => {
                    let digest = library_digest(descriptor).ok_or(RuntimeFailure::UnsupportedPackage)?;
                    arctic(descriptor, "selector_manifest.json", |directory| CandleArcticSelector::load(directory, &digest))
                }
                _ => GliclassRuntimeBackendFactory::default().load(descriptor),
            }
        }),
    }
}

/// An Arctic model loaded from the directory holding its listed `manifest`;
/// a missing manifest, or a package that does not load, is `AssetMismatch`.
fn arctic(descriptor: &ModelPackageDescriptor, manifest: &str,
          load: impl FnOnce(&Path) -> Result<CandleArcticSelector, String>)
    -> Result<Box<dyn ModelRuntimeBackend>, RuntimeFailure> {
    let manifest = descriptor.assets.iter().find(|asset| asset.name == manifest).ok_or(RuntimeFailure::AssetMismatch)?;
    let directory = Path::new(&manifest.path).parent().ok_or(RuntimeFailure::AssetMismatch)?;
    Ok(Box::new(ArcticBackend(load(directory).map_err(|_| RuntimeFailure::AssetMismatch)?)))
}
