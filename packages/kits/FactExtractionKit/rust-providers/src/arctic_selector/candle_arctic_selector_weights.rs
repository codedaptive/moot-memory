//! `CandleArcticSelector`'s weights: loaded on the compute ladder, and released.
use super::arctic_placement_request::arctic_placement_request;
use super::loaded::{Head, Loaded};
use super::CandleArcticSelector;
use candle_core::Device;
use candle_nn::VarBuilder;
use candle_transformers::models::bert::{BertModel, DTYPE};
use std::collections::BTreeMap;

impl CandleArcticSelector {
    pub fn unload(&self) -> Result<(), String> {
        *self.loaded.lock().map_err(|_| "selector lock poisoned")? = None;
        Ok(())
    }
    /// The weights on the compute ladder, recorded under the name and the
    /// preferred unit Swift's load gives (`arctic selector <dir>` from the GPU,
    /// `arctic finder member <dir>` from the Neural Engine). The Rust Arctic
    /// graphs run on the CPU only, so the ladder's only
    /// available unit here is the CPU: the status shows the port's capability
    /// gap (`no <unit> backend in this port`) rather than hiding it.
    pub(super) fn load_weights(&self) -> Result<Loaded, String> {
        use model_runtime_kit::{load_on_ladder, ModelComputeUnit, ModelPlacements};
        let (form, preferred) = arctic_placement_request(&self.manifest.architecture);
        let directory = self.directory.file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default();
        let model = format!("arctic {form} {directory}");
        let loaded = load_on_ladder(&model, preferred, &[ModelComputeUnit::Cpu], ModelPlacements::shared(),
            || "no unit has a backend".to_string(), |_| self.load_weights_on(Device::Cpu));
        match &loaded {
            Ok((_, placement)) => eprintln!("mootx01: fact model {placement}"),
            Err(error) => eprintln!("mootx01: fact model {model}: every unit from {} failed: {error}", preferred.as_str()),
        }
        loaded.map(|(value, _)| value)
    }
    fn load_weights_on(&self, device: Device) -> Result<Loaded, String> {
        // Owned tensors are loaded from bytes, avoiding mutable mmap lifetime assumptions.
        let bytes =
            std::fs::read(self.directory.join("model.safetensors")).map_err(|e| e.to_string())?;
        let vb = VarBuilder::from_buffered_safetensors(bytes, DTYPE, &device)
            .map_err(|e| e.to_string())?;
        let model = BertModel::load(vb.pp("encoder"), &self.config)
            .map_err(|e| format!("selector package encoder: {e}"))?;
        let mut heads = BTreeMap::new();
        for (name, spec) in &self.manifest.heads {
            let head_vb = vb.pp(format!("heads.{name}"));
            let hidden = candle_nn::linear(
                self.config.hidden_size,
                self.manifest.head_hidden_size,
                head_vb.pp("hidden"),
            )
            .map_err(|e| e.to_string())?;
            let output = candle_nn::linear(
                self.manifest.head_hidden_size,
                spec.labels.len(),
                head_vb.pp("output"),
            )
            .map_err(|e| e.to_string())?;
            heads.insert(
                name.clone(),
                Head {
                    spec: spec.clone(),
                    hidden,
                    output,
                },
            );
        }
        Ok(Loaded {
            model,
            heads,
            device,
        })
    }
}
