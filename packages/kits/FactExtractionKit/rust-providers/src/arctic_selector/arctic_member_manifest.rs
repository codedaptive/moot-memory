//! `ArcticMemberManifest`: an Arctic finder member's manifest.
use super::raw_arctic_member_manifest::RawArcticMemberManifest;
use super::ArcticHead;
use model_runtime_kit::RuntimeLabel;
use serde::Deserialize;
use std::collections::BTreeMap;
use std::path::Path;

/// `member_manifest.json` of an Arctic finder member: one subdirectory of a
/// `kgf-finders-v2` package holding an Arctic CLS selector whose only head is
/// `categories`, over one finder's labels, beside `model.safetensors`,
/// `config.json` and `tokenizer.json`. No variant heads: the finders'
/// library is flattened. Schema 1 uses [512]; schema 2 requires strictly
/// increasing integer-literal `sequence_lengths`, each at least 3.
/// `architecture` is `arctic-finder-member-v1`, `heads` is exactly one
/// multilabel `categories` head with distinct, non-empty labels,
/// `head_hidden_size` is at least 1 and `temperature` is positive. Swift:
/// `ArcticMemberManifest`.
#[derive(Clone, Debug, Deserialize)]
#[serde(try_from = "RawArcticMemberManifest")]
pub struct ArcticMemberManifest {
    /// Integer fields read as Swift reads an `Int` (`integral_i64`).
    pub schema_version: i64,
    pub architecture: String,
    pub heads: BTreeMap<String, ArcticHead>,
    pub head_hidden_size: usize,
    pub temperature: f64,
    pub(super) sequence_lengths: Vec<usize>,
}

impl ArcticMemberManifest {
    /// Reads and validates `directory/member_manifest.json`. Any failure is
    /// "invalid Arctic finder member".
    pub fn load(directory: &Path) -> Result<Self, String> {
        let refusal = || "invalid Arctic finder member".to_string();
        let bytes = std::fs::read(directory.join(crate::gliclass_member::MEMBER_MANIFEST)).map_err(|_| refusal())?;
        serde_json::from_slice(&bytes).map_err(|_| refusal())
    }
    /// Effective graph sizes: [512] for schema 1, the validated list for schema 2.
    pub fn sequence_lengths(&self) -> &[usize] {
        &self.sequence_lengths
    }
    /// The categories head's labels, in head order.
    pub fn labels(&self) -> &[String] {
        &self.heads["categories"].labels
    }
    /// The runtime labels: ids are the JSON pair `["categories", label]`, as
    /// the product's Arctic backend names a head's label.
    pub fn routing_labels(&self) -> Vec<RuntimeLabel> {
        self.labels()
            .iter()
            .map(|label| RuntimeLabel {
                id: serde_json::to_string(&("categories", label)).expect("a string pair serializes"),
                text: label.clone(),
            })
            .collect()
    }
}
