//! `GliclassConfig` against a member's shape, and the factory's admission of a package.

use super::*;
use super::gliclass_config::GliclassConfig;
use candle_core::Device;
use model_runtime_kit::{ModelPackageDescriptor, ModelRuntimeBackendFactory, RuntimeFailure};
fn config(max_num_classes: usize) -> GliclassConfig {
    config_with_pooling(max_num_classes, None)
}
fn config_with_pooling(max_num_classes: usize, pooling: Option<&str>) -> GliclassConfig {
    let mut value = serde_json::json!({
        "architecture_type": "uni-encoder", "class_token_index": 50368, "text_token_index": 50369,
        "hidden_size": 384, "max_num_classes": max_num_classes,
        "encoder_config": {"vocab_size": 50371, "hidden_size": 384, "num_hidden_layers": 10,
            "num_attention_heads": 6, "intermediate_size": 576, "max_position_embeddings": 7999,
            "layer_norm_eps": 1e-5, "global_attn_every_n_layers": 3, "global_rope_theta": 160000.0,
            "local_attention": 128, "local_rope_theta": 160000.0}
    });
    if let Some(pooling) = pooling {
        value["class_token_pooling"] = serde_json::json!(pooling);
    }
    serde_json::from_value(value).unwrap()
}
macro_rules! scorer_contract_row {
    ($name:ident, $scorer:literal, $expected:expr) => {
        #[test]
        fn $name() {
            let mut candidate = config(2);
            candidate.scorer_type = $scorer.into();
            let shape = GliclassRuntimeShape { label_capacity: 2, sequence_length: 512,
                temperature: 1.0, class_token_pooling: ClassTokenPooling::Average };
            assert_eq!(candidate.validate(&shape), $expected);
        }
    };
}
scorer_contract_row!(gliclass_factory_contract_cross_attention, "cross-attn", Err(RuntimeFailure::UnsupportedPackage));
scorer_contract_row!(gliclass_factory_contract_unknown_scorer, "other", Err(RuntimeFailure::UnsupportedPackage));
scorer_contract_row!(gliclass_factory_contract_mlp, "mlp", Ok(()));
scorer_contract_row!(gliclass_factory_contract_simple, "simple", Ok(()));

#[test]
fn gliclass_factory_contract_missing_manifest_on_explicit_device() {
    let mut descriptor = ModelPackageDescriptor {
        package_id: String::new(), checkpoint_revision: "test".into(), assets: vec![],
        tokenizer_hash: String::new(), architecture: "gliclass-candle".into(), precision: "fp32".into(),
        backend_abi: "candle-gliclass-v1".into(), adapter_version: "1".into(),
        supported_task_kinds: ["classification".into()].into(), languages: ["en".into()].into(),
        input_limit: 512, output_limit: 0, installed_bytes: 0, estimated_peak_bytes: 1,
    };
    descriptor.package_id = descriptor.derived_package_id().unwrap();
    let result = GliclassRuntimeBackendFactory::on_device(Device::Cpu).load(&descriptor);
    assert!(matches!(&result, Err(RuntimeFailure::UnsupportedPackage)), "got {:?}", result.err());
}

#[test]
fn gliclass_factory_contract_non_modernbert_text_features() {
    use model_runtime_kit::ModelAsset;
    use sha2::{Digest, Sha256};
    let directory = tempfile::tempdir().unwrap();
    let files = [
        ("member_manifest.json", serde_json::to_vec(&serde_json::json!({
            "schema_version": 2, "architecture": "gliclass-finder-member-v1", "runtime": "gliclass-candle",
            "labels": ["age"], "max_labels": 1, "sequence_length": 512, "temperature": 1.0,
            "class_token_pooling": "average"
        })).unwrap()),
        ("config.json", serde_json::to_vec(&serde_json::json!({
            "extract_text_features": true, "encoder_config": {"model_type": "deberta-v2"}
        })).unwrap()),
        ("tokenizer.json", b"{}".to_vec()),
        ("model.safetensors", b"test".to_vec()),
    ];
    let assets: Vec<_> = files.iter().map(|(name, bytes)| {
        let path = directory.path().join(name);
        std::fs::write(&path, bytes).unwrap();
        ModelAsset::new(*name, path.to_str().unwrap(), format!("{:x}", Sha256::digest(bytes)), bytes.len() as i64)
    }).collect();
    let installed_bytes = assets.iter().map(|asset| asset.bytes).sum();
    let mut descriptor = ModelPackageDescriptor {
        package_id: String::new(), checkpoint_revision: "test".into(), assets,
        tokenizer_hash: String::new(), architecture: "gliclass-candle".into(), precision: "fp32".into(),
        backend_abi: "candle-gliclass-v1".into(), adapter_version: "1".into(),
        supported_task_kinds: ["classification".into()].into(), languages: ["en".into()].into(),
        input_limit: 512, output_limit: 0, installed_bytes, estimated_peak_bytes: 1,
    };
    descriptor.package_id = descriptor.derived_package_id().unwrap();
    let result = GliclassRuntimeBackendFactory::on_device(Device::Cpu).load(&descriptor);
    assert!(matches!(&result, Err(RuntimeFailure::UnsupportedPackage)), "got {:?}", result.err());
}

#[test]
fn member_config_pooling_must_agree_with_its_manifest() {
    for pooling in ["first", "average"] {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("member_manifest.json"), serde_json::to_vec(&serde_json::json!({
            "schema_version": 2, "architecture": "gliclass-finder-member-v1", "runtime": "gliclass-candle",
            "labels": ["age", "birthday"], "max_labels": 2, "sequence_length": 1088, "temperature": 1.25,
            "class_token_pooling": pooling
        })).unwrap()).unwrap();
        let manifest = crate::gliclass_member::GliclassMemberManifest::load(dir.path(), "gliclass-candle").unwrap();
        let shape = manifest.shape();
        assert!(config_with_pooling(2, None).validate(&shape).is_ok());
        assert!(config_with_pooling(2, Some(pooling)).validate(&shape).is_ok());
        for other in [if pooling == "first" { "average" } else { "first" }, "max", "First"] {
            assert_eq!(config_with_pooling(2, Some(other)).validate(&shape), Err(RuntimeFailure::UnsupportedPackage));
        }
    }
}
/// A ModernBERT member's last label span ends at the window's end,
/// and its text features come from position 0, in both ports. Rust refuses
/// a `config.json` that sets `extract_text_features` true as an unsupported
/// package; absent or false still loads. Swift reads `config.json` only for its scorer, so there is no Swift
/// twin of this refusal.
#[test]
fn config_that_sets_extract_text_features_true_is_refused() {
    let member = GliclassRuntimeShape { label_capacity: 20, sequence_length: 1088, temperature: 1.44, class_token_pooling: ClassTokenPooling::First };
    let config_with_flag = |max_num_classes: usize, flag: Option<bool>| -> GliclassConfig {
        let mut value = serde_json::json!({
            "architecture_type": "uni-encoder", "class_token_index": 50368, "text_token_index": 50369,
            "hidden_size": 384, "max_num_classes": max_num_classes,
            "encoder_config": {"vocab_size": 50371, "hidden_size": 384, "num_hidden_layers": 10,
                "num_attention_heads": 6, "intermediate_size": 576, "max_position_embeddings": 7999,
                "layer_norm_eps": 1e-5, "global_attn_every_n_layers": 3, "global_rope_theta": 160000.0,
                "local_attention": 128, "local_rope_theta": 160000.0}
        });
        if let Some(flag) = flag {
            value["extract_text_features"] = serde_json::json!(flag);
        }
        serde_json::from_value(value).unwrap()
    };
    assert_eq!(config_with_flag(20, Some(true)).validate(&member), Err(RuntimeFailure::UnsupportedPackage));
    assert!(config_with_flag(20, Some(false)).validate(&member).is_ok());
    assert!(config_with_flag(20, None).validate(&member).is_ok());
}
#[test]
fn non_string_pooling_is_refused() {
    let dir = tempfile::tempdir().unwrap();
    for pooling in [
        serde_json::Value::Null,
        serde_json::json!(7),
        serde_json::json!(true),
        serde_json::json!({"first": null}),
        serde_json::json!({"average": null}),
        serde_json::json!({}),
    ] {
        std::fs::write(dir.path().join("member_manifest.json"), serde_json::to_vec(&serde_json::json!({
            "schema_version": 2, "architecture": "gliclass-finder-member-v1", "runtime": "gliclass-candle",
            "labels": ["age"], "max_labels": 1, "sequence_length": 1088, "temperature": 1.25,
            "class_token_pooling": pooling
        })).unwrap()).unwrap();
        assert_eq!(crate::gliclass_member::GliclassMemberManifest::load(dir.path(), "gliclass-candle").unwrap_err(),
            "invalid GLiClass finder member");
    }
}
#[test]
fn max_num_classes_must_equal_the_package_label_capacity() {
    // The factoid finder's member: 20 labels over 1,088 tokens.
    let member = GliclassRuntimeShape { label_capacity: 20, sequence_length: 1088, temperature: 1.44, class_token_pooling: ClassTokenPooling::Average };
    assert!(config(20).validate(&member).is_ok());
    assert_eq!(config(25).validate(&member), Err(RuntimeFailure::UnsupportedPackage));
    let too_long = GliclassRuntimeShape { sequence_length: 8000, ..member };
    assert_eq!(config(20).validate(&too_long), Err(RuntimeFailure::UnsupportedPackage));
}
