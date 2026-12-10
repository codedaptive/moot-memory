use fact_extraction_kit::FactJudge;
use std::sync::Arc;

/// The runtime backend over one loaded judge. `classify` decodes the payload
/// and answers the judge's confidence as the `true` label's score; a judge
/// error is `InferenceFailed`. `unload` drops the judge and its model.
pub struct FactJudgeRuntimeBackend {
    pub(super) judge: Option<Arc<dyn FactJudge>>,
}

impl FactJudgeRuntimeBackend {
    pub fn new(judge: Arc<dyn FactJudge>) -> Self { Self { judge: Some(judge) } }
}
