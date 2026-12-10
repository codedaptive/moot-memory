use std::sync::atomic::{AtomicBool, Ordering};

use model_runtime_kit::{ClassificationRequest, ModelRuntimeBackend, RuntimeClassification, RuntimeFailure,
    RuntimeGeneration, RuntimeMemorySample, RuntimeScore, StructuredGenerationRequest};

use crate::arctic_selector::CandleArcticSelector;

/// An Arctic selector or finder member as a runtime backend: each label id is
/// a JSON `[head, key]` pair, scored from that head's key (a label naming no
/// head or key is `InferenceFailed`). Its weights load on the first
/// `classify` (`score_heads`), so that load's placement is recorded then, in
/// the process's record.
pub(super) struct ArcticBackend(pub(super) CandleArcticSelector);

impl ModelRuntimeBackend for ArcticBackend {
    fn classify(&mut self, request: &ClassificationRequest, cancelled: &AtomicBool)
        -> Result<RuntimeClassification, RuntimeFailure> {
        if cancelled.load(Ordering::Acquire) { return Err(RuntimeFailure::Cancelled); }
        let heads = self.0.score_heads(&request.text).map_err(|_| RuntimeFailure::InferenceFailed)?;
        let scores = request.labels.iter().map(|label| {
            let (head, key): (String, String) = serde_json::from_str(&label.id).map_err(|_| RuntimeFailure::InferenceFailed)?;
            let value = *heads.get(&head).and_then(|h| h.get(&key)).ok_or(RuntimeFailure::InferenceFailed)?;
            Ok(RuntimeScore { label_id: label.id.clone(), value })
        }).collect::<Result<Vec<_>, RuntimeFailure>>()?;
        Ok(RuntimeClassification { request_id: request.request_id, covered_labels: scores.len(), scores, truncated: false })
    }

    fn generate(&mut self, _: &StructuredGenerationRequest, _: &AtomicBool) -> Result<RuntimeGeneration, RuntimeFailure> {
        Err(RuntimeFailure::UnsupportedPackage)
    }

    fn observed_memory(&self, now_millis: i64) -> RuntimeMemorySample {
        RuntimeMemorySample { resident_bytes: None, worker_bytes: None, sampled_at_millis: now_millis }
    }

    fn unload(&mut self) {
        let _ = self.0.unload();
    }
}
