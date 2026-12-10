//! A standalone Arctic package's `selector_manifest.json`, as the selector reads it.
use super::ArcticHead;
use serde::Deserialize;
use std::collections::BTreeMap;

/// A standalone package's `selector_manifest.json`. `threshold` and `top_k`
/// are optional: without them the selector keeps the 0.5 threshold and no
/// top-k cap (`arctic_findings`). A finder member is read into the same shape
/// from its `ArcticMemberManifest`, with no template digest or policy.
#[derive(Clone, Deserialize)]
pub(super) struct Manifest {
    pub(super) schema_version: u32,
    pub(super) architecture: String,
    pub(super) template_sha256: String,
    pub(super) head_hidden_size: usize,
    pub(super) heads: BTreeMap<String, ArcticHead>,
    #[serde(default)]
    pub(super) threshold: Option<f64>,
    #[serde(default)]
    pub(super) top_k: Option<usize>,
    /// Multilabel logits are divided by this before the sigmoid: 1 for a
    /// standalone package (its manifest carries none), the member manifest's
    /// for a finder member.
    #[serde(skip, default = "unit_temperature")]
    pub(super) temperature: f64,
}
fn unit_temperature() -> f64 {
    1.0
}
