// The fake pair-inference seam the pair scorer tests share.
use std::sync::{Arc, Mutex};

use corpus_kit::encoder::{EncoderError, PairInference};

/// Records every (query, span batch) the fake seam receives and returns a
/// logit derived from the span text so two spans differ.
pub(super) struct FakePairInference {
    /// Shared with the test so the batches stay inspectable after the
    /// seam is boxed into the scorer.
    pub(super) batches: Arc<Mutex<Vec<(String, Vec<String>)>>>,
    /// When set, every batch returns this many logits regardless of input.
    pub(super) forced_count: Option<usize>,
    /// When set, the logit at this pair index (within a batch) is NaN.
    pub(super) poison_index: Option<usize>,
}

impl FakePairInference {
    pub(super) fn new() -> Self {
        Self { batches: Arc::new(Mutex::new(Vec::new())), forced_count: None, poison_index: None }
    }
}

impl PairInference for FakePairInference {
    fn backend(&self) -> &str {
        "fake"
    }

    fn logits(&self, query: &str, spans: &[&str]) -> Result<Vec<f32>, EncoderError> {
        self.batches
            .lock()
            .unwrap()
            .push((query.to_string(), spans.iter().map(|s| s.to_string()).collect()));
        let count = self.forced_count.unwrap_or(spans.len());
        Ok((0..count)
            .map(|i| {
                if Some(i) == self.poison_index {
                    return f32::NAN;
                }
                let span = spans.get(i).copied().unwrap_or("");
                span.len() as f32 - query.len() as f32 / 10.0
            })
            .collect())
    }
}
