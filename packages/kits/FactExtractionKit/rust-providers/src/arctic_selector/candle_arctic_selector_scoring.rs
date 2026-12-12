//! `CandleArcticSelector`'s scoring: head probabilities for a text, and the span's list.
use super::{arctic_findings, graph_length, padded_inputs, CandleArcticSelector};
use candle_core::{IndexOp, Module, Tensor};
use fact_extraction_kit::{FactExtractionError, FactTemplateFinding};
use std::collections::BTreeMap;

pub(crate) const SOURCE_SPLIT_REQUIRED: &str = "selector input requires source splitting";

impl CandleArcticSelector {
    /// The span's list under this standalone package's manifest policy
    /// (`arctic_findings`, threshold 0.5 and no cap when it states none).
    pub fn findings(
        &self,
        categories: &BTreeMap<String, f64>,
        variants: &BTreeMap<String, BTreeMap<String, f64>>,
    ) -> Result<Vec<FactTemplateFinding>, FactExtractionError> {
        arctic_findings(categories, variants, self.manifest.threshold.unwrap_or(0.5), self.manifest.top_k)
    }
    /// The token ids `score_heads` feeds the encoder for `text`: the
    /// selector tokenizer's WordPiece ids with `[CLS]` and `[SEP]` around them.
    pub fn input_ids(&self, text: &str) -> Result<Vec<u32>, String> {
        Ok(self.tokenizer.encode(text, true).map_err(|e| e.to_string())?.get_ids().to_vec())
    }
    pub fn score_heads(
        &self,
        text: &str,
    ) -> Result<BTreeMap<String, BTreeMap<String, f64>>, String> {
        let enc = self
            .tokenizer
            .encode(text, true)
            .map_err(|e| e.to_string())?;
        let length = graph_length(enc.len(), &self.sequence_lengths)
            .ok_or(SOURCE_SPLIT_REQUIRED)?;
        let (padded, mask) = padded_inputs(
            enc.get_ids(), length, self.tokenizer.token_to_id("[PAD]").ok_or("selector tokenizer missing [PAD]")?,
        );
        let mut guard = self.loaded.lock().map_err(|_| "selector lock poisoned")?;
        if guard.is_none() {
            *guard = Some(self.load_weights()?);
        }
        let loaded = guard.as_ref().ok_or("selector unavailable")?;
        let tensor = |data: &[u32]| Tensor::new(data, &loaded.device).and_then(|t| t.unsqueeze(0));
        let ids = tensor(&padded).map_err(|e| e.to_string())?;
        let types = tensor(&vec![0; length]).map_err(|e| e.to_string())?;
        let mask = tensor(&mask).map_err(|e| e.to_string())?;
        let cls = loaded
            .model
            .forward(&ids, &types, Some(&mask))
            .and_then(|t| t.i((.., 0, ..)))
            .map_err(|e| e.to_string())?;
        let mut scores = BTreeMap::new();
        for (name, head) in &loaded.heads {
            let logits = head
                .hidden
                .forward(&cls)
                .and_then(|t| t.tanh())
                .and_then(|t| head.output.forward(&t))
                .and_then(|t| t.flatten_all())
                .and_then(|t| t.to_vec1::<f32>())
                .map_err(|e| e.to_string())?;
            let probabilities = probabilities(&logits, &head.spec.kind, self.manifest.temperature)?;
            scores.insert(
                name.clone(),
                head.spec
                    .labels
                    .iter()
                    .cloned()
                    .zip(probabilities)
                    .collect(),
            );
        }
        Ok(scores)
    }
}
/// A head's probabilities: `sigmoid(logit / temperature)` for a multilabel
/// head, the softmax for a categorical one (only standalone packages carry
/// categorical heads, at temperature 1).
pub(super) fn probabilities(logits: &[f32], kind: &str, temperature: f64) -> Result<Vec<f64>, String> {
    if logits.is_empty() || logits.iter().any(|v| !v.is_finite()) {
        return Err("invalid selector logits".into());
    }
    if kind == "multilabel" {
        return Ok(logits
            .iter()
            .map(|&v| 1.0 / (1.0 + (-(v as f64) / temperature).exp()))
            .collect());
    }
    let max = logits.iter().copied().fold(f32::NEG_INFINITY, f32::max) as f64;
    let exp: Vec<_> = logits.iter().map(|&v| (v as f64 - max).exp()).collect();
    let sum: f64 = exp.iter().sum();
    Ok(exp.into_iter().map(|v| v / sum).collect())
}
