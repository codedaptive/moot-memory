use super::check_judge_start_chip;
use fact_extraction_kit::FactExtractionError;

fn refusal(manifest: &[u8]) -> Option<String> {
    match check_judge_start_chip(manifest) {
        Ok(()) => None,
        Err(FactExtractionError::InvalidRequest(reason)) => Some(reason),
        Err(other) => panic!("unexpected error for {manifest:?}: {other:?}"),
    }
}

#[test]
fn absent_and_supported_chips_are_accepted() {
    for manifest in [
        r#"{}"#,
        r#"{"start_chip":"gpu"}"#,
        r#"{"start_chip":"neural_engine"}"#,
        r#"{"start_chip":"cpu"}"#,
        r#"{"architecture":"cross-encoder-judge-v2","start_chip":"gpu","other":42}"#,
    ] {
        assert_eq!(refusal(manifest.as_bytes()), None, "{manifest}");
    }
}

#[test]
fn unsupported_or_non_string_chips_are_refused() {
    for manifest in [
        r#"{"start_chip":"tpu"}"#,
        r#"{"start_chip":"neural-engine"}"#,
        r#"{"start_chip":"GPU"}"#,
        r#"{"start_chip":""}"#,
        r#"{"start_chip":"ane"}"#,
        r#"{"start_chip":null}"#,
        r#"{"start_chip":0}"#,
        r#"{"start_chip":1.5}"#,
        r#"{"start_chip":true}"#,
        r#"{"start_chip":false}"#,
        r#"{"start_chip":[]}"#,
        r#"{"start_chip":{}}"#,
    ] {
        assert_eq!(refusal(manifest.as_bytes()).as_deref(),
            Some("judge manifest start_chip must be gpu, neural_engine or cpu"), "{manifest}");
    }
}

#[test]
fn invalid_or_non_object_manifests_are_refused() {
    let cases: &[&[u8]] = &[b"", b"{", b"[]", b"null", b"true", b"42", b"\"text\"", &[0xff]];
    for manifest in cases {
        assert_eq!(refusal(manifest).as_deref(), Some("judge manifest is invalid"), "{manifest:?}");
    }
}
