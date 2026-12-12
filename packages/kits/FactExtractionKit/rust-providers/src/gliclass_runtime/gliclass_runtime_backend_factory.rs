//! `GliclassRuntimeBackendFactory`: loads a `gliclass-candle` finder member.

use std::path::{Path, PathBuf};

use candle_core::{DType, Device};
use candle_nn::VarBuilder;
use model_runtime_kit::{
    ModelComputeUnit, ModelPackageDescriptor, ModelRuntimeBackend, ModelRuntimeBackendFactory, RuntimeFailure,
};

use tokenizers::Tokenizer;

use super::gliclass_config::GliclassConfig;
use super::load_prompt_tokenizer::load_prompt_tokenizer_and_tokens;
use super::{
    inference_failure, CandleGliclassScorer, GliclassModel, GliclassRuntimeBackend, GliclassRuntimeShape,
    PromptTokens,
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
        let manifest = GliclassRuntimeShape::member_manifest(descriptor, "gliclass-candle")?;
        let member = Member {
            shape: manifest.shape(),
            text_features: manifest.text_features,
            prompt: load_prompt_tokenizer_and_tokens(&find_asset(descriptor, "tokenizer.json")?)?,
        };
        let config = GliclassConfig::admit(&find_asset(descriptor, "config.json")?, &member.shape, member.text_features, &member.prompt.1)?;
        if let Some(device) = &self.device { return load_gliclass(descriptor, &member, &config, device); }
        let directory = find_asset(descriptor, ".safetensors")?.parent()
            .and_then(|parent| parent.file_name()).map(|name| name.to_string_lossy().into_owned()).unwrap_or_default();
        crate::candle_ladder::load(&format!("gliclass finder member {directory}"), ModelComputeUnit::NeuralEngine,
            |_| RuntimeFailure::UnavailableBackend, |device| load_gliclass(descriptor, &member, &config, device))
    }
}

struct Member {
    shape: GliclassRuntimeShape,
    text_features: bool,
    prompt: (Tokenizer, PromptTokens),
}

fn load_gliclass(
    descriptor: &ModelPackageDescriptor,
    member: &Member,
    config: &GliclassConfig,
    device: &Device,
) -> Result<Box<dyn ModelRuntimeBackend>, RuntimeFailure> {
    let weights = find_asset(descriptor, ".safetensors")?;
    // SAFETY: the checkpoint is read-only and memory-mapped by Candle, from the validated local asset path.
    let vb = unsafe { VarBuilder::from_mmaped_safetensors(&[weights], DType::F32, device) }
        .map_err(inference_failure)?;
    let model = GliclassModel::load(vb, config).map_err(inference_failure)?;
    let (shape, text_features) = (member.shape, member.text_features);
    let scorer = CandleGliclassScorer { model, device: device.clone(), shape, text_features };
    Ok(Box::new(GliclassRuntimeBackend {
        scorer: Some(Box::new(scorer)),
        tokenizer: member.prompt.0.clone(),
        shape,
        tokens: member.prompt.1.clone(),
        text_features,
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
