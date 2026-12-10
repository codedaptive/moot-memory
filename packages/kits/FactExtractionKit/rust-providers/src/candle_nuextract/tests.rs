use fact_extraction_kit::FactAssertionKind;

use super::first_json_object;
use super::parse_first_json_object::parse_first_json_object;
use super::raw_batch::RawBatch;

/// The stop rule on the shared cases: the first complete
/// object, without what follows it; braces inside strings and escaped
/// quotes are not counted. Swift twin: `CoreAINuExtractFactExtractorTests`
/// "the generation ends at its first complete JSON object".
#[test]
fn the_generation_ends_at_its_first_complete_json_object() {
    assert_eq!(first_json_object("{\n    \"age\": []\n}\n"), Some("{\n    \"age\": []\n}"));
    assert_eq!(first_json_object("lead {\"a\": \"}\\\"{\"} trailing {\"b\": 1}"), Some("{\"a\": \"}\\\"{\"}"));
    assert_eq!(first_json_object("{\"a\": {\"b\": []}}}"), Some("{\"a\": {\"b\": []}}"));
    assert_eq!(first_json_object("{\"a\": ["), None);
    assert_eq!(first_json_object("no object"), None);
    // A quote followed by a combining mark is still a quote: the scan is over Unicode scalars.
    assert_eq!(first_json_object("{\"a\": \"\u{0301}}\"} tail"), Some("{\"a\": \"\u{0301}}\"}"));
}

#[test]
fn parser_accepts_one_complete_object_and_ignores_trailing_tokens() {
    let batch: RawBatch =
        parse_first_json_object("prefix {\"facts\":[]} trailing model chatter").unwrap();
    assert_eq!(batch.facts.unwrap().len(), 0);
}

#[test]
fn partial_fact_reaches_grounding_with_missing_fields() {
    let batch: RawBatch = parse_first_json_object(r#"{"facts":[{"subject":"Jack"}]}"#).unwrap();
    assert!(batch
        .facts
        .unwrap()
        .remove(0)
        .into_candidate("Jack's birthday is June 20th.")
        .predicate.is_empty());
}

#[test]
fn pure_extraction_output_receives_host_owned_trust_metadata() {
    let batch: RawBatch = parse_first_json_object(
        r#"{"facts":[{"subject":"Jack","predicate":"birthday","object":"June 20th","evidence":"jack's birthday is june 20th."}]}"#,
    )
    .unwrap();
    let candidate = batch
        .facts
        .unwrap()
        .remove(0)
        .into_candidate("Jack's birthday is June 20th.");
    assert_eq!(candidate.confidence, 0.8);
    assert_eq!(candidate.assertion_kind, FactAssertionKind::Asserted);
    assert!(candidate.search_aliases.is_empty());
}
