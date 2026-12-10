//! `NativeTinyFactPackage`: the version-1 Tiny package and its identity check.
use std::path::Path;
use fact_extraction_kit::FactExtractionError;

#[derive(Debug, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NativeTinyFactPackage {
    pub version: u32,
    pub mode: String,
    pub extractor_revision: String,
    #[serde(rename = "extractorGGUF")]
    pub extractor_gguf: String,
    pub extractor_tokenizer: String,
}

impl NativeTinyFactPackage {
    pub const REVISION: &'static str = "63e2e80c804d9c97f3f19a4aa25613e7beca83c9";

    pub fn validate(&self) -> Result<(), FactExtractionError> {
        if self.version != 1 || self.mode != "all"
            || self.extractor_revision != Self::REVISION
            || !self.extractor_gguf.ends_with(".gguf") {
            return Err(FactExtractionError::InvalidRequest(
                "unsupported Tiny native package identity, mode, or format".into()));
        }
        for value in [&self.extractor_gguf, &self.extractor_tokenizer] {
            let path = Path::new(value);
            if !path.is_absolute() || !path.is_file() {
                return Err(FactExtractionError::Unavailable(
                    "Tiny native asset is unavailable".into()));
            }
        }
        Ok(())
    }
}
