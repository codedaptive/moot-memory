use super::adapter_pairs::adapter_pairs;
use super::bonsai_base::BonsaiBase;
use super::check_max_tokens::check_max_tokens;
use super::check_tokenizer::load_tokenizer;
use super::errors::{failed, unavailable_device};
use super::{bonsai_answer_ids, bonsai_lora_ids};
use candle_core::{Device, Tensor};
use fact_extraction_kit::{FactExtractionError, FactJudge, FactJudgeCandidate, FactJudgment, FactSourceAccess};
use model_runtime_kit::ModelComputeUnit;
use std::path::Path;
use tokenizers::Tokenizer;

/// `bonsai-lora-v1` on candle: the base with the adapter applied at run time.
pub struct CandleBonsaiLoRAJudge {
    base: BonsaiBase,
    tokenizer: Tokenizer,
    /// The tied LM head's rows for the yes ids, then the no ids, [8, hidden] on the CPU.
    yes_rows: Tensor,
    no_rows: Tensor,
}

impl CandleBonsaiLoRAJudge {
    /// Loads the base GGUF, the tokenizer and `adapter.safetensors`
    /// (`layers.<i>.<key>.a` [8, in] and `.b` [out, 8] for the 7 projections
    /// of the last 16 blocks, exactly); a prompt over `max_tokens` (the
    /// package's) is refused. A `max_tokens` outside 1..=2,047 is
    /// `InvalidRequest`, before any file is read.
    ///
    /// The load walks the compute ladder from the GPU (`candle_ladder`): a
    /// GPU that refuses it loads on the CPU, recorded as `bonsai-lora base`.
    pub fn load(base: &Path, tokenizer: &Path, adapter: &Path, max_tokens: usize) -> Result<Self, FactExtractionError> {
        check_max_tokens(max_tokens)?;
        crate::candle_ladder::load("bonsai-lora base", ModelComputeUnit::Gpu, unavailable_device,
            |device| Self::load_on(base, tokenizer, adapter, device.clone(), max_tokens))
    }

    pub(super) fn load_on(base: &Path, tokenizer: &Path, adapter: &Path, device: Device, max_tokens: usize) -> Result<Self, FactExtractionError> {
        check_max_tokens(max_tokens)?;
        let tokenizer = load_tokenizer(tokenizer)?;
        let pairs = adapter_pairs(adapter)?;
        let base = BonsaiBase::load_on(base, pairs, device, max_tokens)?;
        let (yes, no) = bonsai_answer_ids(&tokenizer)?;
        let yes_rows = base.embedding.gather(&yes, &Device::Cpu)?;
        let no_rows = base.embedding.gather(&no, &Device::Cpu)?;
        Ok(Self { base, tokenizer, yes_rows, no_rows })
    }

    /// The prompt's token ids for `candidate` on `span_text`.
    pub fn ids(&self, candidate: &FactJudgeCandidate, span_text: &str) -> Result<Vec<u32>, FactExtractionError> {
        bonsai_lora_ids(&self.tokenizer, candidate, span_text)
    }

    fn p_true(&self, hidden: Vec<f32>) -> candle_core::Result<f64> {
        let h = Tensor::from_vec(hidden, (self.base.embedding.cols, 1), &Device::Cpu)?;
        let lse = |rows: &Tensor| -> candle_core::Result<f64> {
            let logits = rows.matmul(&h)?.flatten_all()?.to_vec1::<f32>()?;
            let max = logits.iter().cloned().fold(f32::NEG_INFINITY, f32::max) as f64;
            Ok(max + logits.iter().map(|&x| (x as f64 - max).exp()).sum::<f64>().ln())
        };
        let margin = lse(&self.yes_rows)? - lse(&self.no_rows)?;
        Ok(1.0 / (1.0 + (-margin).exp()))
    }
}

impl CandleBonsaiLoRAJudge {
    /// P(true) for `candidate` on `span_text`.
    pub fn score(&self, candidate: &FactJudgeCandidate, span_text: &str) -> Result<f64, FactExtractionError> {
        let ids = self.ids(candidate, span_text)?;
        self.p_true(self.base.last_hidden(&ids)?).map_err(failed)
    }
}

impl FactJudge for CandleBonsaiLoRAJudge {
    /// The on-device verdict: `score`'s confidence. The source's access
    /// posture is not consulted, because nothing leaves the device.
    fn judge(&self, candidate: &FactJudgeCandidate, span_text: &str, _source: &FactSourceAccess)
        -> Result<FactJudgment, FactExtractionError> {
        Ok(FactJudgment::Local { confidence: self.score(candidate, span_text)? })
    }
}
