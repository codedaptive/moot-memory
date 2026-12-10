use serde::Deserialize;
use std::collections::BTreeMap;

#[derive(Deserialize)]
pub(super) struct Manifest {
    /// `i64`, not `u32`: a negative or over-range integer is the
    /// unsupported-version refusal, as in Swift (which reads `Int`); a float
    /// token is refused by serde as "invalid" in both ports.
    pub(super) schema_version: i64,
    pub(super) architecture: String,
    pub(super) prompt_format: String,
    pub(super) template_sha256: String,
    pub(super) files_sha256: BTreeMap<String, String>,
    #[serde(default)]
    pub(super) runtime: Option<String>,
    #[serde(default)]
    pub(super) files: Option<BTreeMap<String, String>>,
    #[serde(default)]
    pub(super) max_tokens: Option<i64>,
}
