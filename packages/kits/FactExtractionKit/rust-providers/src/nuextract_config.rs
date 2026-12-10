//! The Tiny extractor's configuration: the engine's files, its recipe and
//! bounds, and the options a process hosting the engine is started with. One
//! configuration supplies the candle NuExtract engine inside the process's
//! `mootai` child (its client, `MootAINuExtractClient`, hosts
//! `worker_arguments` in the child's options after `--`). The child selects
//! the executable it starts.

use std::ffi::OsString;
use std::path::{Path, PathBuf};

use fact_extraction_kit::FactExtractionError;

use crate::nu_extract_architecture::NuExtractArchitecture;

/// The Tiny extractor's configuration (see the module note).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NuExtractWorkerConfig {
    pub gguf_path: PathBuf,
    pub tokenizer_path: PathBuf,
    pub architecture: NuExtractArchitecture,
    pub model_id: String,
    pub model_version: String,
    pub schema_version: String,
    pub maximum_input_characters: usize,
    pub maximum_facts_per_source: usize,
    pub maximum_new_tokens: usize,
    /// The one prefill shape, from the package's verified export receipt. The
    /// worker is handed the number; it never reads the receipt file itself.
    pub prefill_tokens: usize,
    /// The unit the Tiny prefers (`fact_extraction.extractor_unit`): the GPU
    /// by default. The compute ladder moves down from it (`candle_ladder`).
    /// Handed to the engine's host as `--extractor-unit`.
    pub preferred_unit: fact_extraction_kit::FactComputeUnit,
}

impl NuExtractWorkerConfig {
    /// NuExtract 1.5 tiny (Qwen2) at `model_version`, with the product's recipe
    /// and bounds. `MootAIChild` selects the executable used to host the engine.
    pub fn tiny_v1_5(
        gguf_path: impl Into<PathBuf>,
        tokenizer_path: impl Into<PathBuf>,
        model_version: impl Into<String>,
        prefill_tokens: usize,
    ) -> Self {
        Self {
            gguf_path: gguf_path.into(),
            tokenizer_path: tokenizer_path.into(),
            architecture: NuExtractArchitecture::Qwen2,
            model_id: "numind/NuExtract-1.5-tiny".into(),
            model_version: model_version.into(),
            schema_version: "kgfact-extraction-v1".into(),
            maximum_input_characters: 12_000,
            maximum_facts_per_source: 16,
            maximum_new_tokens: 1_024,
            prefill_tokens,
            preferred_unit: fact_extraction_kit::FactComputeUnit::Gpu,
        }
    }

    /// The engine's options, as `mootai serve` takes them after its `--`.
    /// The child's engine (`tiny_engine`) reads them with
    /// `worker_command::parse_arguments`. Paths cross as the OS strings they are.
    pub fn worker_arguments(&self) -> Vec<OsString> {
        let mut arguments: Vec<OsString> = Vec::new();
        let mut flag = |name: &str, value: OsString| { arguments.push(name.into()); arguments.push(value); };
        flag("--gguf", self.gguf_path.clone().into_os_string());
        flag("--tokenizer", self.tokenizer_path.clone().into_os_string());
        flag("--architecture", self.architecture.argument().into());
        flag("--model-id", self.model_id.clone().into());
        flag("--model-version", self.model_version.clone().into());
        flag("--schema-version", self.schema_version.clone().into());
        flag("--maximum-input-characters", self.maximum_input_characters.to_string().into());
        flag("--maximum-facts", self.maximum_facts_per_source.to_string().into());
        flag("--maximum-new-tokens", self.maximum_new_tokens.to_string().into());
        flag("--prefill-tokens", self.prefill_tokens.to_string().into());
        flag("--extractor-unit", self.preferred_unit.as_str().into());
        arguments
    }

    /// The engine's files are regular files and its identity and bounds are
    /// set. `MootAINuExtractClient` checks this; the `MootAIChild` owns the
    /// executable's validation separately.
    pub(crate) fn validate_engine(&self) -> Result<(), FactExtractionError> {
        regular_file("GGUF model", &self.gguf_path)?;
        regular_file("tokenizer", &self.tokenizer_path)?;
        if self.model_id.is_empty()
            || self.model_version.is_empty()
            || self.schema_version.is_empty()
            || self.maximum_input_characters == 0
            || self.maximum_facts_per_source == 0
            || self.maximum_new_tokens == 0
            || self.prefill_tokens == 0
        {
            return Err(FactExtractionError::InvalidRequest(
                "NuExtract worker configuration contains an empty identity or zero bound".into(),
            ));
        }
        Ok(())
    }
}

/// `path` is a regular file; `label` names it in the error.
fn regular_file(label: &str, path: &Path) -> Result<(), FactExtractionError> {
    let metadata = std::fs::metadata(path).map_err(|error| {
        FactExtractionError::Unavailable(format!("{label} {} is unavailable: {error}", path.display()))
    })?;
    if !metadata.is_file() {
        return Err(FactExtractionError::Unavailable(format!("{label} {} is not a regular file", path.display())));
    }
    Ok(())
}
