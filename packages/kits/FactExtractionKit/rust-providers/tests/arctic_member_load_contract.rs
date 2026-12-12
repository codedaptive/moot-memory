//! Rust-only member encoder validation (R-347, 1.5).
use fact_extraction_kit_providers::{ArcticMemberManifest, CandleArcticSelector};
use serde_json::json;

fn member(schema: usize, lengths: Option<&[usize]>, model_type: Option<&str>, positions: usize) -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    let mut manifest = json!({"schema_version": schema, "architecture": "arctic-finder-member-v1",
        "head_hidden_size": 1, "temperature": 1.0,
        "heads": {"categories": {"kind": "multilabel", "labels": ["age"]}}});
    if let Some(lengths) = lengths { manifest["sequence_lengths"] = json!(lengths); }
    let mut config = json!({"vocab_size": 5, "hidden_size": 4, "num_hidden_layers": 1,
        "num_attention_heads": 1, "intermediate_size": 4, "hidden_act": "gelu",
        "hidden_dropout_prob": 0.0, "attention_probs_dropout_prob": 0.0,
        "max_position_embeddings": positions, "type_vocab_size": 2,
        "initializer_range": 0.02, "layer_norm_eps": 1e-12, "pad_token_id": 0});
    if let Some(model_type) = model_type { config["model_type"] = json!(model_type); }
    let tokenizer = json!({"version": "1.0", "truncation": null, "padding": null, "added_tokens": [],
        "normalizer": null, "pre_tokenizer": null, "post_processor": null, "decoder": null,
        "model": {"type": "WordPiece", "unk_token": "[UNK]", "continuing_subword_prefix": "##",
            "max_input_chars_per_word": 100,
            "vocab": {"[PAD]": 0, "[UNK]": 1, "[CLS]": 2, "[SEP]": 3, "age": 4}}});
    for (name, value) in [("member_manifest.json", manifest), ("config.json", config), ("tokenizer.json", tokenizer)] {
        std::fs::write(dir.path().join(name), serde_json::to_vec(&value).unwrap()).unwrap();
    }
    std::fs::write(dir.path().join("model.safetensors"), b"placeholder weights").unwrap();
    dir
}

#[test]
fn direct_deserialize_yields_effective_sequence_lengths() {
    for (schema, lengths, expected) in [
        (1, None, &[512][..]),
        (1, Some(&[2048][..]), &[512][..]),
        (2, Some(&[512, 2048][..]), &[512, 2048][..]),
    ] {
        let dir = member(schema, lengths, None, 2048);
        let bytes = std::fs::read(dir.path().join("member_manifest.json")).unwrap();
        let direct: ArcticMemberManifest = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(direct.sequence_lengths(), expected, "schema {schema}, input {lengths:?}");
        assert_eq!(direct.sequence_lengths(), ArcticMemberManifest::load(dir.path()).unwrap().sequence_lengths());
    }
    let dir = member(2, Some(&[512]), None, 512);
    let path = dir.path().join("member_manifest.json");
    let mut value: serde_json::Value = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
    value["sequence_lengths"] = json!([512.0]);
    assert!(serde_json::from_slice::<ArcticMemberManifest>(&serde_json::to_vec(&value).unwrap()).is_err(), "schema 2 float token must be refused");
}

#[test]
fn member_refuses_non_bert_model_type() {
    for model_type in ["nomic_bert", "xlm-roberta"] {
        let dir = member(1, None, Some(model_type), 512);
        let error = CandleArcticSelector::load_member(dir.path()).err().expect(model_type);
        assert!(error.contains("invalid Arctic finder member") && error.contains(model_type), "{model_type}: {error}");
    }
}

#[test]
fn member_accepts_absent_and_bert_model_type() {
    for model_type in [None, Some("bert")] {
        let dir = member(1, None, model_type, 512);
        assert!(CandleArcticSelector::load_member(dir.path()).is_ok(), "{model_type:?}");
    }
}

#[test]
fn member_requires_positions_for_largest_length() {
    let dir = member(2, Some(&[512, 2048]), Some("bert"), 512);
    assert_eq!(ArcticMemberManifest::load(dir.path()).unwrap().sequence_lengths(), &[512, 2048]);
    assert!(CandleArcticSelector::load_member(dir.path()).is_err());
}

#[test]
fn schema_one_sequence_lengths_default_to_512() {
    let dir = member(1, None, None, 512);
    assert_eq!(ArcticMemberManifest::load(dir.path()).unwrap().sequence_lengths(), &[512]);
}
