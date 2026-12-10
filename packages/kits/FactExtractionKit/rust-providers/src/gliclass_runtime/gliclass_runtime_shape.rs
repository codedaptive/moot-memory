//! `GliclassRuntimeShape`: the static limits a GLiClass finder member runs under.
use super::ClassTokenPooling;
use model_runtime_kit::{ModelPackageDescriptor, RuntimeFailure};
use std::path::Path;

/// The static limits a GLiClass finder member runs under, as its
/// `member_manifest.json` states them.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GliclassRuntimeShape {
    /// Most labels per request; the config's `max_num_classes` must equal it.
    pub label_capacity: usize,
    /// Token positions per window, specials and label block included.
    pub sequence_length: usize,
    /// Logits are divided by this before the sigmoid (1 leaves them as trained).
    pub temperature: f64,
    /// Class feature pooling stated by the member manifest.
    pub class_token_pooling: ClassTokenPooling,
}

impl GliclassRuntimeShape {
    /// The finder member manifest's shape, from the `member_manifest.json`
    /// asset the descriptor lists (fully validated for `runtime`). A
    /// descriptor that lists none, or an invalid manifest, is
    /// `UnsupportedPackage`. Swift: `GliclassRuntimeShape.forPackage`.
    pub fn for_package(descriptor: &ModelPackageDescriptor, runtime: &str) -> Result<Self, RuntimeFailure> {
        let Some(asset) = descriptor.assets.iter().find(|a| a.name == crate::gliclass_member::MEMBER_MANIFEST) else {
            return Err(RuntimeFailure::UnsupportedPackage);
        };
        let directory = Path::new(&asset.path).parent().ok_or(RuntimeFailure::AssetMismatch)?;
        crate::gliclass_member::GliclassMemberManifest::load(directory, runtime)
            .map(|manifest| manifest.shape())
            .map_err(|_| RuntimeFailure::UnsupportedPackage)
    }
}
