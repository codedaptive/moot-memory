use super::*;
use fact_extraction_kit::FactJudgeCandidate;
use std::collections::BTreeMap;

fn candidate(template: &str, fields: &[(&str, &str)]) -> FactJudgeCandidate {
    FactJudgeCandidate {
        template: template.into(),
        variant: Some("None".into()),
        fields: fields.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect::<BTreeMap<_, _>>(),
    }
}

#[test]
fn a_text_over_the_package_limit_is_refused_with_the_shared_reason() {
    assert_eq!(length_refusal(1024, 1024), None);
    assert_eq!(
        length_refusal(1100, 1024).as_deref(),
        Some("bonsai judge: text is 1100 tokens, over the package's max_tokens 1024")
    );
}

#[test]
fn the_heads_claim_drops_empty_fields_and_spaces_the_template() {
    let c = candidate("item_state", &[("subject", "Maya"), ("object", ""), ("action", "left")]);
    assert_eq!(heads_claim(&c), "item state (action: left; subject: Maya)");
    assert_eq!(heads_claim(&candidate("event", &[])), "event ()");
}

#[test]
fn the_heads_state_strips_the_span_as_python_does() {
    let c = candidate("age", &[("value", "34")]);
    let [state, yes, no] = heads_texts(&c, "\u{1C} Maya is 34.\n\u{3000}");
    assert_eq!(state, "Maya is 34.\n\nThe text states this fact: age (value: 34)");
    assert_eq!(yes, "true: Yes. This is true: The text states this fact: age (value: 34)");
    assert_eq!(no, "false: No. This is false: The text states this fact: age (value: 34)");
}

#[test]
fn the_lora_claim_is_python_json_with_sorted_keys_and_no_variant() {
    let c = candidate("issue", &[("cue", "var[\"x\"]\\n\t\u{01}é"), ("action", "")]);
    assert_eq!(
        lora_claim(&c),
        "{\"fields\": {\"action\": \"\", \"cue\": \"var[\\\"x\\\"]\\\\n\\t\\u0001é\"}, \"template\": \"issue\"}"
    );
    assert_eq!(lora_claim(&candidate("event", &[])), "{\"fields\": {}, \"template\": \"event\"}");
}
