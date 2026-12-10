//! `GliclassMemberManifest`: a GLiClass finder member's manifest and its checks.
use crate::gliclass_runtime::{ClassTokenPooling, GliclassRuntimeShape};
use serde::Deserialize;
use std::path::Path;
use super::{GLICLASS_MEMBER_ARCHITECTURE, MEMBER_MANIFEST};

/// `member_manifest.json` of a GLiClass finder member, beside its model files
/// (`model.safetensors`, `config.json` and `tokenizer.json` for
/// `gliclass-candle`).
///
/// Valid only when `schema_version` is 2, `class_token_pooling` is `first` or
/// `average`, `architecture` is
/// `gliclass-finder-member-v1`, `runtime` is the loading port's
/// (`gliclass-candle` in Rust), `labels` is non-empty and strictly sorted,
/// `max_labels` equals the label count, and `sequence_length` and
/// `temperature` are positive. `FactFinderPackage` also requires the labels to
/// equal its finder's; the runtime also requires `config.json`'s
/// `max_num_classes` to equal `max_labels`, the encoder to have at least
/// `sequence_length` positions, and any stated `class_token_pooling` to equal
/// the manifest's mode; an absent mode leaves the manifest authoritative.
/// The runtime divides each logit by the temperature before the sigmoid, so
/// the probabilities are calibrated.
#[derive(Clone, Debug, Deserialize)]
pub struct GliclassMemberManifest {
    /// Integer fields read as Swift reads an `Int` (`integral_i64`).
    #[serde(deserialize_with = "fact_extraction_kit::integral_i64")]
    pub schema_version: i64,
    pub architecture: String,
    pub runtime: String,
    pub labels: Vec<String>,
    #[serde(deserialize_with = "fact_extraction_kit::integral_usize")]
    pub max_labels: usize,
    #[serde(deserialize_with = "fact_extraction_kit::integral_usize")]
    pub sequence_length: usize,
    pub temperature: f64,
    /// Required class feature pooling mode, authoritative for the runtime.
    pub class_token_pooling: ClassTokenPooling,
}

impl GliclassMemberManifest {
    /// Reads and validates `directory/member_manifest.json` for `runtime`
    /// (`gliclass-candle`). Any failure is "invalid GLiClass finder member".
    pub fn load(directory: &Path, runtime: &str) -> Result<Self, String> {
        let refusal = || "invalid GLiClass finder member".to_string();
        let manifest: Self = std::fs::read(directory.join(MEMBER_MANIFEST))
            .ok()
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
            .ok_or_else(refusal)?;
        if manifest.schema_version != 2
            || manifest.architecture != GLICLASS_MEMBER_ARCHITECTURE
            || manifest.runtime != runtime
            || manifest.labels.is_empty()
            || !manifest.labels.windows(2).all(|pair| pair[0] < pair[1])
            || manifest.max_labels != manifest.labels.len()
            || manifest.sequence_length == 0
            || !(manifest.temperature.is_finite() && manifest.temperature > 0.0)
        {
            return Err(refusal());
        }
        Ok(manifest)
    }

    /// The runtime shape this member states.
    pub fn shape(&self) -> GliclassRuntimeShape {
        GliclassRuntimeShape {
            label_capacity: self.max_labels,
            sequence_length: self.sequence_length,
            temperature: self.temperature,
            class_token_pooling: self.class_token_pooling,
        }
    }
}
