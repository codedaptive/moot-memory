use std::fs::File;
use std::path::Path;

use candle_core::quantized::gguf_file;
use candle_core::Device;
use crate::nuextract_qwen2::NuExtractQwen2;
use fact_extraction_kit::{FactComputeUnit, FactExtractorModelSpec};
use model_runtime_kit::ModelPlacements;
use tokenizers::Tokenizer;

use crate::nu_extract_architecture::NuExtractArchitecture;
use super::quantized_model::QuantizedModel;

pub struct CandleNuExtract {
    pub(super) model: QuantizedModel,
    pub(super) tokenizer: Tokenizer,
    pub(super) device: Device,
    pub(super) stop_tokens: Vec<u32>,
    pub(super) context_length: usize,
    pub(super) maximum_new_tokens: usize,
    /// The one prefill shape, from the package's verified export receipt. candle
    /// runs each prompt at its own length (no per-shape compilation), so there
    /// is nothing to pad; a longer prompt is refused, the same rule as the
    /// Core AI engine.
    pub(super) prefill_tokens: usize,
    pub(super) spec: FactExtractorModelSpec,
}

impl CandleNuExtract {
    /// Loads the Tiny on the compute ladder from `preferred_unit`
    /// (`fact_extraction.extractor_unit`, the GPU by default; `candle_ladder`):
    /// Metal on macOS, then the CPU, each rung a fresh load, the placement
    /// recorded as `tiny` in `placements` and logged once. An engine
    /// preference starts at the GPU, since this port has no engine backend,
    /// and its log line says so.
    #[allow(clippy::too_many_arguments)]
    pub fn load(
        gguf_path: &Path,
        tokenizer_path: &Path,
        architecture: NuExtractArchitecture,
        maximum_new_tokens: usize,
        prefill_tokens: usize,
        spec: FactExtractorModelSpec,
        preferred_unit: FactComputeUnit,
        placements: &ModelPlacements,
    ) -> Result<Self, String> {
        let preferred = crate::model_compute_unit::model_compute_unit(preferred_unit);
        crate::candle_ladder::load_recording("tiny", preferred, placements, |reason| reason, |device| {
            Self::load_on(gguf_path, tokenizer_path, architecture, maximum_new_tokens, prefill_tokens, spec.clone(),
                device.clone())
        }).map(|(engine, _)| engine)
    }

    /// One load of the Tiny on `device`.
    fn load_on(
        gguf_path: &Path,
        tokenizer_path: &Path,
        architecture: NuExtractArchitecture,
        maximum_new_tokens: usize,
        prefill_tokens: usize,
        spec: FactExtractorModelSpec,
        device: Device,
    ) -> Result<Self, String> {
        let mut file = File::open(gguf_path)
            .map_err(|error| format!("open GGUF {}: {error}", gguf_path.display()))?;
        let content = gguf_file::Content::read(&mut file)
            .map_err(|error| format!("parse GGUF {}: {error}", gguf_path.display()))?;
        let context_key = match architecture {
            NuExtractArchitecture::Qwen2 => "qwen2.context_length",
        };
        let context_length = content
            .metadata
            .get(context_key)
            .ok_or_else(|| format!("GGUF is missing {context_key}"))?
            .to_u32()
            .map_err(|error| format!("read {context_key}: {error}"))?
            as usize;
        if context_length <= maximum_new_tokens + 1 {
            return Err(format!(
                "model context {context_length} does not fit generation budget {maximum_new_tokens}"
            ));
        }
        if prefill_tokens == 0 || prefill_tokens > context_length {
            return Err(format!(
                "export receipt prefill shape {prefill_tokens} is outside model context {context_length}"
            ));
        }
        let model = match architecture {
            NuExtractArchitecture::Qwen2 => QuantizedModel::Qwen2(
                NuExtractQwen2::from_gguf(content, &mut file, &device)
                    .map_err(|error| format!("load Qwen2 GGUF: {error}"))?,
            ),
        };
        let mut tokenizer = Tokenizer::from_file(tokenizer_path)
            .map_err(|error| format!("load tokenizer {}: {error}", tokenizer_path.display()))?;
        tokenizer
            .with_truncation(None)
            .map_err(|error| format!("disable tokenizer truncation: {error}"))?;
        let stop_tokens = ["<|endoftext|>", "<|end|>", "<|im_end|>"]
            .iter()
            .filter_map(|token| tokenizer.token_to_id(token))
            .collect();
        Ok(Self {
            model,
            tokenizer,
            device,
            stop_tokens,
            context_length,
            maximum_new_tokens,
            prefill_tokens,
            spec,
        })
    }
}
