// Contract tests for model file-set alternatives.

use super::file_sets;

#[test]
fn minilm_has_only_the_candle_set() {
    let sets = file_sets("minilm-l6-v2-w60").unwrap();
    assert_eq!(sets.len(), 1);
    assert_eq!(sets[0].files, &["config.json", "tokenizer.json", "model.safetensors", "vocab.txt"]);
    assert_eq!(sets[0].graph_dir, None);
}

#[test]
fn arctic_has_candle_and_onnx_sets() {
    let sets = file_sets("arctic-embed-s-w60").unwrap();
    assert_eq!(sets.len(), 2);
    assert_eq!(sets[0].files, &["config.json", "tokenizer.json", "model.safetensors", "vocab.txt"]);
    assert_eq!(sets[0].graph_dir, None);
    assert_eq!(sets[1].files, &["vocab.txt"]);
    assert_eq!(sets[1].graph_dir, Some("ArcticEmbedS"));
}

#[test]
fn cross_encoder_has_candle_and_onnx_sets() {
    let sets = file_sets("ms-marco-minilm-l6-cross-v1").unwrap();
    assert_eq!(sets.len(), 2);
    assert_eq!(sets[0].files, &["config.json", "tokenizer.json", "model.safetensors", "vocab.txt"]);
    assert_eq!(sets[0].graph_dir, None);
    assert_eq!(sets[1].files, &["vocab.txt"]);
    assert_eq!(sets[1].graph_dir, Some("MsMarcoMinilmL6CrossV1"));
}

#[test]
fn unknown_model_has_no_file_sets() {
    assert!(file_sets("unknown-model").is_none());
}
