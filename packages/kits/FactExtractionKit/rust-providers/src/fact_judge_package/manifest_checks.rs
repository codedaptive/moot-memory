use super::manifest::Manifest;
use super::support::invalid;
use super::{BONSAI_HEADS_ARCHITECTURE, BONSAI_LORA_ARCHITECTURE, CROSS_ENCODER_ARCHITECTURE, JUDGE_RUNTIME_ONNX};
use fact_extraction_kit::FactExtractionError;
use std::collections::{BTreeMap, BTreeSet};

/// The roles a model package's `files` must name, exactly.
fn model_roles(architecture: &str) -> &'static [&'static str] {
    match architecture {
        BONSAI_HEADS_ARCHITECTURE => &["base", "heads", "tokenizer"],
        CROSS_ENCODER_ARCHITECTURE => &["model", "tokenizer"],
        _ => &["adapter", "base", "tokenizer"],
    }
}

/// A model judge's own `prompt_format` id on `runtime` (one that passed
/// `judge_runtime_rule`), or `None` when this port has none for it.
pub(super) fn own_prompt_format(architecture: &str, runtime: Option<&str>) -> Option<&'static str> {
    match (architecture, runtime) {
        (BONSAI_HEADS_ARCHITECTURE, _) => Some(crate::bonsai_judge_text::BONSAI_HEADS_PROMPT_FORMAT),
        (BONSAI_LORA_ARCHITECTURE, _) => Some(crate::bonsai_judge_text::BONSAI_LORA_PROMPT_FORMAT),
        (CROSS_ENCODER_ARCHITECTURE, Some(JUDGE_RUNTIME_ONNX)) => Some(crate::cross_encoder_judge_text::CROSS_ENCODER_PROMPT_FORMAT_V2),
        _ => None,
    }
}

/// A model package's `max_tokens`: present and in 1..=2,047 (the lab's text
/// cap); for a Bonsai package the longest judge text its base takes, for the
/// cross-encoder the pair length.
pub(super) fn check_max_tokens(max_tokens: Option<i64>) -> Result<usize, FactExtractionError> {
    match max_tokens {
        None => Err(invalid("judge package names no max_tokens")),
        Some(n) if n < 1 || n > crate::bonsai_judge_text::BONSAI_TEXT_TOKEN_CAP as i64 => {
            Err(invalid("judge max_tokens is outside 1...2047"))
        }
        Some(n) => Ok(n as usize),
    }
}

/// A package-relative path: `/`-separated, with no empty, `.` or `..`
/// component (so no leading `/`), and no backslash.
fn is_package_path(path: &str) -> bool {
    !path.contains('\\') && path.split('/').all(|c| !c.is_empty() && c != "." && c != "..")
}

/// `files` names exactly the judge's roles, each a valid path to a file
/// pinned in `files_sha256`.
pub(super) fn check_roles(manifest: &Manifest) -> Result<BTreeMap<String, String>, FactExtractionError> {
    let files = manifest.files.as_ref().ok_or_else(|| invalid("judge package names no files"))?;
    let roles: BTreeSet<&str> = files.keys().map(String::as_str).collect();
    let wanted: BTreeSet<&str> = model_roles(&manifest.architecture).iter().copied().collect();
    if roles != wanted {
        return Err(invalid("judge files name the wrong roles"));
    }
    for path in files.values() {
        if !is_package_path(path) {
            return Err(invalid("judge files name an invalid path"));
        }
        if !manifest.files_sha256.contains_key(path) {
            return Err(invalid("judge files name a file files_sha256 does not pin"));
        }
    }
    Ok(files.clone())
}
