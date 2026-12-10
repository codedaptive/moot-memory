use std::collections::BTreeMap;
use std::path::PathBuf;

use fact_extraction_kit::{FactComputeUnit, FactExtractorKind, FactExtractorModelSpec};

use crate::nu_extract_architecture::NuExtractArchitecture;

/// The Tiny engine's options as `parse_arguments` reads them. The fields are
/// `pub(crate)` because `tiny_engine` loads the engine from them.
pub(crate) struct Configuration {
    pub(crate) gguf: PathBuf,
    pub(crate) tokenizer: PathBuf,
    pub(crate) architecture: NuExtractArchitecture,
    pub(crate) maximum_new_tokens: usize,
    pub(crate) prefill_tokens: usize,
    pub(crate) spec: FactExtractorModelSpec,
    /// `--extractor-unit` (`neural-engine`, `gpu` or `cpu`), the GPU when absent.
    pub(crate) preferred_unit: FactComputeUnit,
}

/// Whether the Tiny engine's options are well formed, without loading it.
/// The `mootai` binary in `apps/mootx01/rust` calls this before `mootai bench`.
pub fn check_arguments(arguments: impl Iterator<Item = String>) -> Result<(), String> {
    parse_arguments(arguments).map(|_| ())
}

/// Read the Tiny engine options for `TinyEngine::load`, the engine loader of
/// the Tiny's operation (`tiny_extraction_operation`) and of `mootai bench`
/// (`tiny_extraction_bench`).
pub(crate) fn parse_arguments(arguments: impl Iterator<Item = String>) -> Result<Configuration, String> {
    let mut arguments = arguments;
    let mut values = BTreeMap::new();
    while let Some(flag) = arguments.next() {
        if !flag.starts_with("--") {
            return Err(format!("unexpected argument {flag:?}"));
        }
        let value = arguments
            .next()
            .ok_or_else(|| format!("missing value for {flag}"))?;
        if values.insert(flag.clone(), value).is_some() {
            return Err(format!("duplicate argument {flag}"));
        }
    }
    let take = |values: &mut BTreeMap<String, String>, name: &str| {
        values
            .remove(name)
            .ok_or_else(|| format!("missing required argument {name}"))
    };
    let parse_usize = |values: &mut BTreeMap<String, String>, name: &str| {
        let raw = take(values, name)?;
        raw.parse::<usize>()
            .map_err(|error| format!("invalid {name} value {raw:?}: {error}"))
    };
    let gguf = PathBuf::from(take(&mut values, "--gguf")?);
    let tokenizer = PathBuf::from(take(&mut values, "--tokenizer")?);
    let architecture = match take(&mut values, "--architecture")?.as_str() {
        "qwen2" => NuExtractArchitecture::Qwen2,
        value => return Err(format!("unsupported architecture {value:?}")),
    };
    let model_id = take(&mut values, "--model-id")?;
    let model_version = take(&mut values, "--model-version")?;
    let schema_version = take(&mut values, "--schema-version")?;
    let maximum_input_characters = parse_usize(&mut values, "--maximum-input-characters")?;
    let maximum_facts_per_source = parse_usize(&mut values, "--maximum-facts")?;
    let maximum_new_tokens = parse_usize(&mut values, "--maximum-new-tokens")?;
    let prefill_tokens = parse_usize(&mut values, "--prefill-tokens")?;
    let preferred_unit = match values.remove("--extractor-unit") {
        None => FactComputeUnit::Gpu,
        Some(name) => FactComputeUnit::named(&name).ok_or_else(|| format!("unsupported extractor unit {name:?}"))?,
    };
    if !values.is_empty() {
        return Err(format!(
            "unknown arguments: {:?}",
            values.keys().collect::<Vec<_>>()
        ));
    }
    if maximum_input_characters == 0 || maximum_facts_per_source == 0 || maximum_new_tokens == 0
        || prefill_tokens == 0 {
        return Err("numeric bounds must be greater than zero".into());
    }
    Ok(Configuration {
        gguf,
        tokenizer,
        architecture,
        maximum_new_tokens,
        prefill_tokens,
        preferred_unit,
        spec: FactExtractorModelSpec {
            provider_id: "nuextract-candle-worker".into(),
            model_id,
            model_version,
            schema_version,
            extractor_kind: FactExtractorKind::SpecializedModel,
            maximum_input_characters,
            maximum_facts_per_source,
        },
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn arguments(extra: &[&str]) -> impl Iterator<Item = String> {
        let base = ["--gguf", "/m.gguf", "--tokenizer", "/t.json", "--architecture", "qwen2", "--model-id", "m",
            "--model-version", "v", "--schema-version", "s", "--maximum-input-characters", "1",
            "--maximum-facts", "1", "--maximum-new-tokens", "1"];
        base.iter().chain(extra.iter()).map(|value| value.to_string()).collect::<Vec<_>>().into_iter()
    }

    #[test]
    fn the_worker_takes_the_receipt_shape_as_a_required_prefill_tokens() {
        let configuration = parse_arguments(arguments(&["--prefill-tokens", "1024"])).unwrap();
        assert_eq!(configuration.prefill_tokens, 1024);
        assert!(parse_arguments(arguments(&[])).is_err());
        assert!(parse_arguments(arguments(&["--prefill-tokens", "0"])).is_err());
    }

    /// `extractor_unit=neural_engine` reaches the child as `--extractor-unit
    /// neural-engine`, and the child asks for that unit first (the ladder then
    /// starts at the GPU, this port's first available unit). Absent is the GPU.
    #[test]
    fn the_worker_takes_the_extractor_unit() {
        let default = parse_arguments(arguments(&["--prefill-tokens", "8"])).unwrap();
        assert_eq!(default.preferred_unit, FactComputeUnit::Gpu);
        let engine = parse_arguments(arguments(&["--prefill-tokens", "8", "--extractor-unit", "neural-engine"])).unwrap();
        assert_eq!(engine.preferred_unit, FactComputeUnit::NeuralEngine);
        assert!(parse_arguments(arguments(&["--prefill-tokens", "8", "--extractor-unit", "neural_engine"])).is_err());
    }
}
