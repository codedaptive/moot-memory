use std::sync::atomic::AtomicBool;

use model_runtime_kit::{ClassificationRequest, ModelRuntimeBackend, RuntimeFailure};
use serde_json::json;

use super::ArcticBackend;
use crate::arctic_selector::CandleArcticSelector;

fn member() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    let manifest = json!({"schema_version": 1, "architecture": "arctic-finder-member-v1",
        "head_hidden_size": 1, "temperature": 1.0,
        "heads": {"categories": {"kind": "multilabel", "labels": ["age"]}}});
    let config = json!({"vocab_size": 5, "hidden_size": 4, "num_hidden_layers": 1,
        "num_attention_heads": 1, "intermediate_size": 4, "hidden_act": "gelu",
        "hidden_dropout_prob": 0.0, "attention_probs_dropout_prob": 0.0,
        "max_position_embeddings": 512, "type_vocab_size": 2,
        "initializer_range": 0.02, "layer_norm_eps": 1e-12, "pad_token_id": 0});
    let tokenizer = json!({"version": "1.0", "truncation": null, "padding": null, "added_tokens": [],
        "normalizer": null, "pre_tokenizer": {"type": "Whitespace"}, "post_processor": null, "decoder": null,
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
fn an_input_over_the_largest_sequence_length_is_request_limit_exceeded() {
    let dir = member();
    let mut backend = ArcticBackend(CandleArcticSelector::load_member(dir.path()).unwrap());
    let request = ClassificationRequest {
        request_id: uuid::Uuid::new_v4(),
        text: vec!["age"; 600].join(" "),
        labels: vec![],
        multi_label: true,
        task_recipe: "arctic-finder-member-v1".into(),
        limit: 0,
        deadline_millis: i64::MAX,
    };
    assert_eq!(backend.classify(&request, &AtomicBool::new(false)).err(), Some(RuntimeFailure::RequestLimitExceeded));
}
