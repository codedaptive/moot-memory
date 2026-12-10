use super::FactJudgeLoader;
use fact_extraction_kit::{FactExtractionError, FactJudge, FactJudgeCandidate, FactJudgment, FactSourceAccess};
use std::sync::Arc;

/// A model judge that loads its model on its first call (`FactJudgeLoader::load`)
/// and keeps it. A failed load is kept too, so every later call fails at once
/// with the same `InvalidRequest`, as Swift keeps a failed compile.
pub(super) struct LazyFactJudge {
    pub(super) loader: FactJudgeLoader,
    pub(super) loaded: std::sync::OnceLock<Result<Arc<dyn FactJudge>, String>>,
}

impl FactJudge for LazyFactJudge {
    fn judge(&self, candidate: &FactJudgeCandidate, span_text: &str, source: &FactSourceAccess)
        -> Result<FactJudgment, FactExtractionError> {
        let loaded = self.loaded.get_or_init(|| self.loader.load().map_err(|error| match error {
            FactExtractionError::InvalidRequest(reason) => reason,
            other => other.to_string(),
        }));
        match loaded {
            Ok(judge) => judge.judge(candidate, span_text, source),
            Err(reason) => Err(FactExtractionError::InvalidRequest(reason.clone())),
        }
    }
}
