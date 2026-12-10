//! `CandleArcticSelector`: the Arctic CLS selector, and the load of a standalone package.
use super::loaded::Loaded;
use super::manifest::Manifest;
use super::template_directory_digest;
use super::validate_policy::validate_policy;
use candle_transformers::models::bert::Config;
use std::{
    path::{Path, PathBuf},
    sync::Mutex,
};
use tokenizers::Tokenizer;

/// Tokenizer and manifest remain resident; encoder/head tensors are loaded on
/// first score and released by `unload`, or when this provider is dropped.
pub struct CandleArcticSelector {
    pub(super) directory: PathBuf,
    pub(super) manifest: Manifest,
    pub(super) tokenizer: Tokenizer,
    pub(super) config: Config,
    pub(super) sequence_lengths: Vec<usize>,
    pub(super) loaded: Mutex<Option<Loaded>>,
}
impl CandleArcticSelector {
    pub fn load(directory: &Path, expected_template_sha256: &str) -> Result<Self, String> {
        let manifest: Manifest = serde_json::from_slice(
            &std::fs::read(directory.join("selector_manifest.json")).map_err(|e| e.to_string())?,
        )
        .map_err(|e| e.to_string())?;
        if manifest.schema_version != 1 || manifest.architecture != "arctic-cls-multihead-v1" {
            return Err("unsupported Arctic selector package manifest".into());
        }
        if expected_template_sha256.len() != 64
            || !expected_template_sha256
                .bytes()
                .all(|b| b.is_ascii_hexdigit())
            || manifest.template_sha256 != expected_template_sha256
        {
            return Err("selector template digest mismatch".into());
        }
        if template_directory_digest(&directory.join("templates"))? != expected_template_sha256 {
            return Err("selector package template bytes mismatch".into());
        }
        validate_policy(manifest.threshold, manifest.top_k)?;
        if manifest.head_hidden_size == 0 || !manifest.heads.contains_key("categories") {
            return Err("selector missing category head or hidden width".into());
        }
        for (name, head) in &manifest.heads {
            if head.labels.is_empty()
                || head.labels.iter().any(|s| s.is_empty())
                || head
                    .labels
                    .iter()
                    .collect::<std::collections::BTreeSet<_>>()
                    .len()
                    != head.labels.len()
                || !matches!(head.kind.as_str(), "multilabel" | "categorical")
            {
                return Err(format!("invalid selector head {name}"));
            }
        }
        if manifest.heads["categories"].kind != "multilabel"
            || manifest
                .heads
                .iter()
                .any(|(name, head)| name.starts_with("variant__") && head.kind != "multilabel")
        {
            return Err("routing heads must be multilabel".into());
        }
        Self::load_weights_config(directory, manifest, vec![512])
    }
}
