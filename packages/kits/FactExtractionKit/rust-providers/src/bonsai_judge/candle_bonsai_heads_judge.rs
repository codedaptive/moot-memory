use super::bonsai_base::BonsaiBase;
use super::bonsai_heads_ids;
use super::check_max_tokens::check_max_tokens;
use super::check_tokenizer::load_tokenizer;
use super::errors::{failed, invalid, unavailable_device};
use super::float_tensors::float_tensors;
use super::head::Head;
use candle_core::{Device, Tensor, D};
use fact_extraction_kit::{FactExtractionError, FactJudge, FactJudgeCandidate, FactJudgment, FactSourceAccess};
use model_runtime_kit::ModelComputeUnit;
use std::collections::BTreeMap;
use std::path::Path;
use tokenizers::Tokenizer;

/// `e6_heads`: `exp(logit_scale)` is clamped at 100 (CLM's InfoNCE cap).
const HEADS_SCALE_MAX: f64 = 100.0;

fn l2_normalised(x: &Tensor) -> candle_core::Result<Tensor> {
    x.broadcast_div(&x.sqr()?.sum_keepdim(D::Minus1)?.sqrt()?)
}

/// `bonsai-heads-v1` on candle: the base plus the state and answer heads.
pub struct CandleBonsaiHeadsJudge {
    base: BonsaiBase,
    tokenizer: Tokenizer,
    state_head: Head,
    answer_head: Head,
    scale: f64,
}

impl CandleBonsaiHeadsJudge {
    /// Loads the base GGUF, the tokenizer and `heads.safetensors`
    /// (`state_head.*`, `action_head.*`, `logit_scale`; nothing else); a text
    /// over `max_tokens` (the package's) is refused. A `max_tokens` outside
    /// 1..=2,047 is `InvalidRequest`, before any file is read.
    ///
    /// The load walks the compute ladder from the GPU (`candle_ladder`): a
    /// GPU that refuses it loads on the CPU, recorded as `bonsai-heads base`.
    pub fn load(base: &Path, tokenizer: &Path, heads: &Path, max_tokens: usize) -> Result<Self, FactExtractionError> {
        check_max_tokens(max_tokens)?;
        crate::candle_ladder::load("bonsai-heads base", ModelComputeUnit::Gpu, unavailable_device,
            |device| Self::load_on(base, tokenizer, heads, device.clone(), max_tokens))
    }

    pub(super) fn load_on(base: &Path, tokenizer: &Path, heads: &Path, device: Device, max_tokens: usize) -> Result<Self, FactExtractionError> {
        check_max_tokens(max_tokens)?;
        let tokenizer = load_tokenizer(tokenizer)?;
        let mut tensors = float_tensors(heads, "heads file")?;
        let logit_scale = tensors.remove("logit_scale").ok_or_else(|| invalid("the heads have no logit_scale"))?;
        let logit_scale = logit_scale.flatten_all().and_then(|t| t.to_vec1::<f32>()).map_err(failed)?;
        let [logit_scale] = logit_scale[..] else { return Err(invalid("logit_scale is not one value")) };
        let base = BonsaiBase::load_on(base, BTreeMap::new(), device, max_tokens)?;
        let hidden = base.embedding.cols;
        let state_head = Head::take(&mut tensors, "state_head", hidden)?;
        let answer_head = Head::take(&mut tensors, "action_head", hidden)?;
        if let Some(extra) = tensors.keys().next() {
            return Err(invalid(format!("the heads file holds {extra}, which no head reads")));
        }
        if state_head.output.weight().dims() != answer_head.output.weight().dims() {
            return Err(invalid("the state and answer heads project to different widths"));
        }
        Ok(Self { base, tokenizer, state_head, answer_head, scale: (logit_scale as f64).exp().min(HEADS_SCALE_MAX) })
    }

    /// The three texts' token ids for `candidate` on `span_text`.
    pub fn ids(&self, candidate: &FactJudgeCandidate, span_text: &str) -> Result<[Vec<u32>; 3], FactExtractionError> {
        bonsai_heads_ids(&self.tokenizer, candidate, span_text)
    }

    fn p_true(&self, hidden: [Vec<f32>; 3]) -> candle_core::Result<f64> {
        let [s, t, f] = hidden.map(|h| Tensor::from_vec(h, (1, self.base.embedding.cols), &Device::Cpu));
        let zs = l2_normalised(&self.state_head.forward(&l2_normalised(&s?)?)?)?;
        let zt = l2_normalised(&self.answer_head.forward(&l2_normalised(&t?)?)?)?;
        let zf = l2_normalised(&self.answer_head.forward(&l2_normalised(&f?)?)?)?;
        let cos_true = (&zs * &zt)?.sum_all()?.to_scalar::<f32>()? as f64;
        let cos_false = (&zs * &zf)?.sum_all()?.to_scalar::<f32>()? as f64;
        // softmax([s·cos_true, s·cos_false])[0]
        Ok(1.0 / (1.0 + (self.scale * (cos_false - cos_true)).exp()))
    }
}

impl CandleBonsaiHeadsJudge {
    /// P(true) for `candidate` on `span_text`.
    pub fn score(&self, candidate: &FactJudgeCandidate, span_text: &str) -> Result<f64, FactExtractionError> {
        let [state, yes, no] = self.ids(candidate, span_text)?;
        // Every text is checked before any is run, in state, true, false order (as Swift).
        for text in [&state, &yes, &no] {
            self.base.check(text)?;
        }
        let hidden = [self.base.last_hidden(&state)?, self.base.last_hidden(&yes)?, self.base.last_hidden(&no)?];
        self.p_true(hidden).map_err(failed)
    }
}

impl FactJudge for CandleBonsaiHeadsJudge {
    /// The on-device verdict: `score`'s confidence. The source's access
    /// posture is not consulted, because nothing leaves the device.
    fn judge(&self, candidate: &FactJudgeCandidate, span_text: &str, _source: &FactSourceAccess)
        -> Result<FactJudgment, FactExtractionError> {
        Ok(FactJudgment::Local { confidence: self.score(candidate, span_text)? })
    }
}
