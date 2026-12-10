use fact_extraction_kit::FactJudgeCandidate;

/// `e6_heads.claim_text`: the template with `_` as space, then the non-empty
/// fields as `name: value` joined by `; `, in name order (the lab's
/// candidate comes from JSON written with `sort_keys`), in parentheses.
pub fn heads_claim(candidate: &FactJudgeCandidate) -> String {
    let fields: Vec<String> =
        candidate.fields.iter().filter(|(_, v)| !v.is_empty()).map(|(k, v)| format!("{k}: {v}")).collect();
    format!("{} ({})", candidate.template.replace('_', " "), fields.join("; "))
}
