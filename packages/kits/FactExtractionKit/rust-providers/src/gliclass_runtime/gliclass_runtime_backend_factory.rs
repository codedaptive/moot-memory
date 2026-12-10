//! `GliclassRuntimeBackendFactory`: loads a `gliclass-candle` finder member.

use std::path::{Path, PathBuf};

use candle_core::{DType, Device};
use candle_nn::VarBuilder;
use model_runtime_kit::{
    ModelComputeUnit, ModelPackageDescriptor, ModelRuntimeBackend, ModelRuntimeBackendFactory, RuntimeFailure,
};

use super::gliclass_config::GliclassConfig;
use super::{
    inference_failure, load_prompt_tokenizer, CandleGliclassScorer, GliclassModel, GliclassRuntimeBackend,
    GliclassRuntimeShape,
};

/// Factory for the explicitly feature-gated `gliclass-candle` package: a
/// finder member, which its `member_manifest.json` makes one.
///
/// Before any device is touched the package is admitted: its assets hash as
/// listed, its manifest gives the shape (no manifest, or an invalid one, is
/// `UnsupportedPackage`) and its `config.json` fits that shape
/// (`GliclassConfig::admit`). The default factory then loads on the compute
/// ladder (`candle_ladder`): a member prefers the Neural Engine, which this
/// port lacks, so it starts at the GPU (Metal on macOS) with that recorded; a
/// refused GPU loads on the CPU, recorded. Callers that need a specific device
/// (the CPU parity tests) construct the factory with `on_device`, which loads
/// there and nowhere else.
#[derive(Clone, Debug, Default)]
pub struct GliclassRuntimeBackendFactory {
    /// An explicit device; none walks the compute ladder.
    device: Option<Device>,
}

impl GliclassRuntimeBackendFactory {
    pub fn on_device(device: Device) -> Self {
        Self { device: Some(device) }
    }
}

impl ModelRuntimeBackendFactory for GliclassRuntimeBackendFactory {
    fn load(
        &self,
        descriptor: &ModelPackageDescriptor,
    ) -> Result<Box<dyn ModelRuntimeBackend>, RuntimeFailure> {
        if descriptor.architecture != "gliclass-candle"
            || !descriptor.supported_task_kinds.contains("classification")
        {
            return Err(RuntimeFailure::UnsupportedPackage);
        }
        descriptor.validate_assets()?;
        let shape = GliclassRuntimeShape::for_package(descriptor, "gliclass-candle")?;
        let config = GliclassConfig::admit(&find_asset(descriptor, "config.json")?, &shape)?;
        if let Some(device) = &self.device { return load_gliclass(descriptor, shape, &config, device); }
        let directory = find_asset(descriptor, ".safetensors")?.parent()
            .and_then(|parent| parent.file_name()).map(|name| name.to_string_lossy().into_owned()).unwrap_or_default();
        // The name Swift's load logs (`CoreAIGliclassWindowScorer`), so a status reads the same in both ports.
        crate::candle_ladder::load(&format!("gliclass finder member {directory}"), ModelComputeUnit::NeuralEngine,
            |_| RuntimeFailure::UnavailableBackend, |device| load_gliclass(descriptor, shape, &config, device))
    }
}

/// One load of an admitted `gliclass-candle` member on `device`.
fn load_gliclass(
    descriptor: &ModelPackageDescriptor,
    shape: GliclassRuntimeShape,
    config: &GliclassConfig,
    device: &Device,
) -> Result<Box<dyn ModelRuntimeBackend>, RuntimeFailure> {
    let weights = find_asset(descriptor, ".safetensors")?;
    let tokenizer = load_prompt_tokenizer(&find_asset(descriptor, "tokenizer.json")?)?;
    // The checkpoint is read-only and memory-mapped by Candle. The unsafe
    // call is confined to the validated local asset path.
    let vb = unsafe { VarBuilder::from_mmaped_safetensors(&[weights], DType::F32, device) }
        .map_err(inference_failure)?;
    let model = GliclassModel::load(vb, config).map_err(inference_failure)?;
    let scorer = CandleGliclassScorer { model, device: device.clone(), shape };
    Ok(Box::new(GliclassRuntimeBackend {
        scorer: Some(Box::new(scorer)),
        tokenizer,
        shape,
        class_token_id: config.class_token_index,
        text_token_id: config.text_token_index,
    }))
}

fn find_asset(
    descriptor: &ModelPackageDescriptor,
    suffix: &str,
) -> Result<PathBuf, RuntimeFailure> {
    // Configuration names must match exactly: tokenizer_config.json is not
    // config.json. Reject ambiguous packages rather than depend on file order.
    let mut matches = descriptor.assets.iter().filter(|asset| {
        let path = Path::new(&asset.path);
        let name = path.file_name().and_then(|name| name.to_str()).unwrap_or("");
        if suffix.starts_with('.') { name.ends_with(suffix) } else { name == suffix }
    });
    let asset = matches.next().ok_or(RuntimeFailure::AssetMismatch)?;
    if matches.next().is_some() { return Err(RuntimeFailure::AssetMismatch); }
    Ok(PathBuf::from(&asset.path))
}
