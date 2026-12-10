use super::CrossEncoderTokenizer;
use crate::cross_encoder_judge_text::{
    claim, length_refusal, pack_chunks, padded_feed, split_sentences, CrossEncoderPromptFormat, CHUNK_TOKENS, PAIR_SPECIALS,
};
use crate::cross_encoder_scorer::CrossEncoderScorer;
use crate::onnx_cross_encoder::OnnxCrossEncoder;
use fact_extraction_kit::{FactExtractionError, FactJudgeCandidate};
use std::path::Path;
use std::sync::{Arc, OnceLock};

const NOT_A_PROBABILITY: &str = "cross-encoder judge: P(true) is not a probability";

/// How the judge's model seam is made: called once, on the first chunk to score.
type ScorerLoader = Box<dyn Fn() -> Result<Arc<dyn CrossEncoderScorer>, FactExtractionError> + Send + Sync>;

/// The judge over a tokenizer and a model seam: the claim (`claim`) is refused
/// when it leaves no premise token (`length_refusal`), before the model is
/// loaded or any chunk scored; otherwise the span is rendered as
/// `cross-encoder-nli-chunkmax-v2` (the format the Rust port's `onnx`
/// packages carry), each premise chunk's pair is padded and scored, and the
/// verdict is the maximum P(true) over the chunks. A P(true) that is not a
/// number in [0, 1] is `InferenceFailed` ("cross-encoder judge: P(true) is
/// not a probability").
///
/// The model loads on the first chunk scored and is kept. A failed load is
/// kept too, so every later call fails at once with the same
/// `InvalidRequest`, as `fact_judge_package`'s `LazyFactJudge` keeps one.
pub struct CrossEncoderJudge {
    tokenizer: CrossEncoderTokenizer,
    loader: ScorerLoader,
    scorer: OnceLock<Result<Arc<dyn CrossEncoderScorer>, String>>,
    max_tokens: usize,
}

impl CrossEncoderJudge {
    /// A judge over a scorer already loaded.
    pub fn new(tokenizer: CrossEncoderTokenizer, scorer: Arc<dyn CrossEncoderScorer>, max_tokens: usize) -> Self {
        Self::lazy(tokenizer, move || Ok(scorer.clone()), max_tokens)
    }

    /// A judge whose scorer `loader` makes on the first chunk it scores.
    pub fn lazy(
        tokenizer: CrossEncoderTokenizer,
        loader: impl Fn() -> Result<Arc<dyn CrossEncoderScorer>, FactExtractionError> + Send + Sync + 'static,
        max_tokens: usize,
    ) -> Self {
        Self { tokenizer, loader: Box::new(loader), scorer: OnceLock::new(), max_tokens }
    }

    /// The package's judge from its role paths: the tokenizer read and checked
    /// now, as at package read; the ONNX model (`OnnxCrossEncoder::load`) on
    /// the first chunk scored, once `verify` (the package's files hashed
    /// again) passes.
    pub fn load(
        model: &Path,
        tokenizer: &Path,
        max_tokens: usize,
        verify: impl Fn() -> Result<(), FactExtractionError> + Send + Sync + 'static,
    ) -> Result<Self, FactExtractionError> {
        let tokenizer = CrossEncoderTokenizer::load(tokenizer)?;
        let model = model.to_path_buf();
        Ok(Self::lazy(tokenizer, move || {
            verify()?;
            Ok(Arc::new(OnnxCrossEncoder::load(&model)?))
        }, max_tokens))
    }

    fn scorer(&self) -> Result<&Arc<dyn CrossEncoderScorer>, FactExtractionError> {
        let loaded = self.scorer.get_or_init(|| (self.loader)().map_err(|error| match error {
            FactExtractionError::InvalidRequest(reason) => reason,
            other => other.to_string(),
        }));
        loaded.as_ref().map_err(|reason| FactExtractionError::InvalidRequest(reason.clone()))
    }

    /// P(true) for `candidate` on `span_text`.
    pub fn score(&self, candidate: &FactJudgeCandidate, span_text: &str) -> Result<f64, FactExtractionError> {
        let claim_ids = self.tokenizer.encode(&claim(candidate));
        if let Some(reason) = length_refusal(claim_ids.len() + PAIR_SPECIALS, self.max_tokens) {
            return Err(FactExtractionError::InferenceFailed(reason));
        }
        let sentences = split_sentences(span_text, CrossEncoderPromptFormat::ChunkmaxV2);
        let mut best = 0.0f64;
        for chunk in pack_chunks(&sentences, CHUNK_TOKENS, |s| self.tokenizer.encode(s).len()) {
            let pair = self.tokenizer.pair_of(self.tokenizer.encode(&chunk), &claim_ids, self.max_tokens);
            let (input_ids, mask) = padded_feed(&pair, self.max_tokens, self.tokenizer.pad);
            let p = f64::from(self.scorer()?.p_true(&input_ids, &mask)?);
            if !(0.0..=1.0).contains(&p) {
                return Err(FactExtractionError::InferenceFailed(NOT_A_PROBABILITY.into()));
            }
            best = best.max(p);
        }
        Ok(best)
    }
}
