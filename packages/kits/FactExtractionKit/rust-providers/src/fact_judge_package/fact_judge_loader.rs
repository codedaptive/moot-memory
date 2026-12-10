use super::model_files::model_judge;
use super::verified_before_load::verified_before_load;
use super::verify_files::verify_files;
use super::StubFactJudge;
use fact_extraction_kit::{FactExtractionError, FactJudge};
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Arc;

/// How a validated package's judge loads: the stub's table (the bytes the
/// package verified, kept, never read again), or the model judge over the
/// package's role paths, hashed again just before the model is read
/// (`verified_before_load`). The runtime's judge backend loads one per backend
/// load (`fact_judge_runtime::FactJudgeBackendRegistry`), so a judge unloaded
/// when idle loads afresh without re-validating the manifest.
#[derive(Clone, Debug)]
pub struct FactJudgeLoader {
    pub(super) directory: PathBuf,
    pub(super) architecture: String,
    /// The model judge's roles, `None` for the stub.
    pub(super) files: Option<BTreeMap<String, String>>,
    pub(super) max_tokens: Option<usize>,
    pub(super) files_sha256: BTreeMap<String, String>,
    /// The stub's verified table bytes, `None` for a model package.
    pub(super) stub_table: Option<Vec<u8>>,
}

impl FactJudgeLoader {
    /// A judge over the package's files.
    pub fn load(&self) -> Result<Arc<dyn FactJudge>, FactExtractionError> {
        match &self.files {
            None => Ok(Arc::new(StubFactJudge::new(self.stub_table.as_deref().unwrap_or_default())?)),
            // The model is read long after the package hashed the files (on the
            // judge's first call, or a reload after an idle unload); they are
            // hashed again just before every read.
            Some(files) => verified_before_load(
                || verify_files(&self.directory, &self.files_sha256),
                || model_judge(&self.directory, &self.architecture, files, &self.files_sha256, self.max_tokens.expect("set with files")),
            ),
        }
    }
}
