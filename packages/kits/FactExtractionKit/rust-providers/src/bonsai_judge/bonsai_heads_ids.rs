use super::encode::encode;
use crate::bonsai_judge_text::{heads_texts, BONSAI_TEXT_TOKEN_CAP};
use fact_extraction_kit::{FactExtractionError, FactJudgeCandidate};
use tokenizers::Tokenizer;

/// `heads_texts` as token ids, truncated as the lab truncates them: the state
/// keeps its last 2,047 tokens and each answer its first 2,047.
pub fn bonsai_heads_ids(
    tokenizer: &Tokenizer,
    candidate: &FactJudgeCandidate,
    span_text: &str,
) -> Result<[Vec<u32>; 3], FactExtractionError> {
    let [state, yes, no] = heads_texts(candidate, span_text);
    let mut state = encode(tokenizer, &state)?;
    if state.len() > BONSAI_TEXT_TOKEN_CAP {
        state.drain(..state.len() - BONSAI_TEXT_TOKEN_CAP);
    }
    let mut yes = encode(tokenizer, &yes)?;
    yes.truncate(BONSAI_TEXT_TOKEN_CAP);
    let mut no = encode(tokenizer, &no)?;
    no.truncate(BONSAI_TEXT_TOKEN_CAP);
    Ok([state, yes, no])
}
