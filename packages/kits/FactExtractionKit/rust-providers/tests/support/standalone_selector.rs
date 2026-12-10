//! Builds a standalone Arctic selector with a real tokenizer fixture.
//! Included by `#[path]` from `tests/main.rs` and `tests/integration/main.rs`;
//! it is no test target of its own.

use fact_extraction_kit_providers::arctic_selector::{template_directory_digest, CandleArcticSelector};
use serde_json::json;

pub fn standalone_selector(dir: &tempfile::TempDir) -> CandleArcticSelector {
    std::fs::create_dir(dir.path().join("templates")).unwrap();
    std::fs::write(dir.path().join("templates/age.json"), r#"{"schema_version":2,"template":"age","parent":"Demographics","shape":"factoid","bit":0,"fields":["subject","value","qualifier"],"field_types":{"subject":"string","value":"string","qualifier":"string"},"required_fields":["subject","value"],"variants":{},"slot_map":{"subject":["subject"],"value":["age"]},"fixed":{},"extras":[],"projection":{"subject":["subject"],"predicates":[{"predicate":"other_fact","object":"value"}]}}"#).unwrap();
    let digest = template_directory_digest(&dir.path().join("templates")).unwrap();
    let manifest = json!({"schema_version": 1, "architecture": "arctic-cls-multihead-v1",
        "template_sha256": digest, "head_hidden_size": 1,
        "heads": {"categories": {"kind": "multilabel", "labels": ["age"]}}});
    let config = json!({"vocab_size": 5, "hidden_size": 4, "num_hidden_layers": 1,
        "num_attention_heads": 1, "intermediate_size": 4, "hidden_act": "gelu",
        "hidden_dropout_prob": 0.0, "attention_probs_dropout_prob": 0.0,
        "max_position_embeddings": 512, "type_vocab_size": 2,
        "initializer_range": 0.02, "layer_norm_eps": 1e-12, "pad_token_id": 0});
    let added_tokens: Vec<_> = ["[PAD]", "[UNK]", "[CLS]", "[SEP]"].iter().enumerate()
        .map(|(id, content)| json!({"id": id, "content": content, "single_word": false,
            "lstrip": false, "rstrip": false, "normalized": false, "special": true})).collect();
    let tokenizer = json!({"version": "1.0", "truncation": null, "padding": null, "added_tokens": added_tokens,
        "normalizer": {"type": "BertNormalizer", "clean_text": true, "handle_chinese_chars": true,
            "strip_accents": null, "lowercase": true},
        "pre_tokenizer": {"type": "BertPreTokenizer"},
        "post_processor": {"type": "BertProcessing", "sep": ["[SEP]", 3], "cls": ["[CLS]", 2]},
        "decoder": null, "model": {"type": "WordPiece", "unk_token": "[UNK]",
            "continuing_subword_prefix": "##", "max_input_chars_per_word": 100,
            "vocab": {"[PAD]": 0, "[UNK]": 1, "[CLS]": 2, "[SEP]": 3, "hello": 4}}});
    for (name, value) in [("selector_manifest.json", manifest), ("config.json", config), ("tokenizer.json", tokenizer)] {
        std::fs::write(dir.path().join(name), serde_json::to_vec(&value).unwrap()).unwrap();
    }
    std::fs::write(dir.path().join("model.safetensors"), b"placeholder weights").unwrap();
    CandleArcticSelector::load(dir.path(), &digest).unwrap()
}
