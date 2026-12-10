use super::python_json_string;
use fact_extraction_kit::FactJudgeCandidate;

/// `e6_data.build_judge`'s claim: `{"template", "fields"}` as
/// `json.dumps(candidate, ensure_ascii=False, sort_keys=True)`. Every field
/// is kept, empty or not, as the lab keeps them; the variant is not part of
/// the lab's candidate.
pub fn lora_claim(candidate: &FactJudgeCandidate) -> String {
    let fields: Vec<String> = candidate
        .fields
        .iter()
        .map(|(k, v)| format!("{}: {}", python_json_string(k), python_json_string(v)))
        .collect();
    format!("{{\"fields\": {{{}}}, \"template\": {}}}", fields.join(", "), python_json_string(&candidate.template))
}
