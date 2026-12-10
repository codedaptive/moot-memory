use super::{heads_claim, python_strip};
use fact_extraction_kit::FactJudgeCandidate;

/// `e6_heads.texts`: the state, the true answer and the false answer.
pub fn heads_texts(candidate: &FactJudgeCandidate, span_text: &str) -> [String; 3] {
    let instruction = format!("The text states this fact: {}", heads_claim(candidate));
    [
        format!("{}\n\n{instruction}", python_strip(span_text)),
        format!("true: Yes. This is true: {instruction}"),
        format!("false: No. This is false: {instruction}"),
    ]
}
