use super::*;
use super::gliclass_config::GliclassConfig;
use candle_core::Device;
use model_runtime_kit::{ModelPackageDescriptor, ModelRuntimeBackendFactory, RuntimeFailure};
use serde_json::{json, Value};
fn english_tokens() -> PromptTokens {
    PromptTokens { open: 50_281, close: 50_282, label: 50_368, separator: 50_369, pad: 50_283,
        open_token: "[CLS]".into(), close_token: "[SEP]".into() }
}
fn config_value(max_num_classes: usize) -> Value {
    json!({
        "architecture_type": "uni-encoder", "class_token_index": 50368, "text_token_index": 50369,
        "hidden_size": 384, "max_num_classes": max_num_classes,
        "encoder_config": {"vocab_size": 50371, "hidden_size": 384, "num_hidden_layers": 10,
            "num_attention_heads": 6, "intermediate_size": 576, "max_position_embeddings": 7999,
            "layer_norm_eps": 1e-5, "global_attn_every_n_layers": 3, "global_rope_theta": 160000.0,
            "local_attention": 128, "local_rope_theta": 160000.0}
    })
}
fn config(max_num_classes: usize) -> GliclassConfig {
    config_with_pooling(max_num_classes, None)
}
fn config_with_pooling(max_num_classes: usize, pooling: Option<&str>) -> GliclassConfig {
    let mut value = config_value(max_num_classes);
    if let Some(pooling) = pooling {
        value["class_token_pooling"] = json!(pooling);
    }
    serde_json::from_value(value).unwrap()
}
fn shape(label_capacity: usize) -> GliclassRuntimeShape {
    GliclassRuntimeShape { label_capacity, sequence_length: 512, temperature: 1.0, class_token_pooling: ClassTokenPooling::Average }
}
macro_rules! scorer_contract_row {
    ($name:ident, $scorer:literal, $expected:expr) => {
        #[test]
        fn $name() {
            let mut candidate = config(2);
            candidate.scorer_type = $scorer.into();
            assert_eq!(candidate.validate(&shape(2), false, &english_tokens()), $expected);
        }
    };
}
scorer_contract_row!(gliclass_factory_contract_unknown_scorer, "other", Err(RuntimeFailure::UnsupportedPackage));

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
    let english_tokenizer = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../Tests/Conformance/gliclass_tokenizer_v1.json");
    let files = [
        ("member_manifest.json", serde_json::to_vec(&json!({
            "schema_version": 2, "architecture": "gliclass-finder-member-v1", "runtime": "gliclass-candle",
            "labels": ["age"], "max_labels": 1, "sequence_length": 512, "temperature": 1.0,
            "class_token_pooling": "average"
        })).unwrap()),
        ("config.json", serde_json::to_vec(&json!({
            "extract_text_features": true, "encoder_config": {"model_type": "deberta-v2"}
        })).unwrap()),
        ("tokenizer.json", std::fs::read(english_tokenizer).unwrap()),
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
        std::fs::write(dir.path().join("member_manifest.json"), serde_json::to_vec(&json!({
            "schema_version": 2, "architecture": "gliclass-finder-member-v1", "runtime": "gliclass-candle",
            "labels": ["age", "birthday"], "max_labels": 2, "sequence_length": 1088, "temperature": 1.25,
            "class_token_pooling": pooling
        })).unwrap()).unwrap();
        let manifest = crate::gliclass_member::GliclassMemberManifest::load(dir.path(), "gliclass-candle").unwrap();
        let shape = manifest.shape();
        let tokens = english_tokens();
        assert!(config_with_pooling(2, None).validate(&shape, false, &tokens).is_ok());
        assert!(config_with_pooling(2, Some(pooling)).validate(&shape, false, &tokens).is_ok());
        for other in [if pooling == "first" { "average" } else { "first" }, "max", "First"] {
            assert_eq!(config_with_pooling(2, Some(other)).validate(&shape, false, &tokens), Err(RuntimeFailure::UnsupportedPackage));
        }
    }
}

#[test]
fn text_features_pair_with_the_scorer() {
    let refused = Err(RuntimeFailure::UnsupportedPackage);
    let rows: [(&str, bool, Option<bool>, Option<&str>, Result<(), RuntimeFailure>); 10] = [
        ("text features with cross-attn", true, Some(true), Some("cross-attn"), Ok(())),
        ("no text features with mlp", false, Some(false), Some("mlp"), Ok(())),
        ("no text features with simple", false, None, Some("simple"), Ok(())),
        ("no text features with the absent scorer", false, None, None, Ok(())),
        ("text features with mlp", true, Some(true), Some("mlp"), refused.clone()),
        ("text features with simple", true, Some(true), Some("simple"), refused.clone()),
        ("cross-attn without text features", false, Some(false), Some("cross-attn"), refused.clone()),
        ("text features with another scorer", true, Some(true), Some("other"), refused.clone()),
        ("config flag set, member flag off", false, Some(true), Some("cross-attn"), refused.clone()),
        ("member flag on, config flag absent", true, None, Some("cross-attn"), refused),
    ];
    for (name, text_features, flag, scorer, expected) in rows {
        let mut value = config_value(2);
        if let Some(flag) = flag {
            value["extract_text_features"] = json!(flag);
        }
        if let Some(scorer) = scorer {
            value["scorer_type"] = json!(scorer);
        }
        let config: GliclassConfig = serde_json::from_value(value).unwrap();
        assert_eq!(config.validate(&shape(2), text_features, &english_tokens()), expected, "{name}");
    }
}

#[test]
fn config_ids_must_equal_the_tokenizers() {
    let rows: [(&str, &str, Value, bool); 6] = [
        ("the tokenizer's label id", "class_token_index", json!(50368), true),
        ("the tokenizer's separator id", "text_token_index", json!(50369), true),
        ("the tokenizer's pad id", "pad_token_id", json!(50283), true),
        ("another label id", "class_token_index", json!(256000), false),
        ("another separator id", "text_token_index", json!(256001), false),
        ("another pad id", "pad_token_id", json!(0), false),
    ];
    for (name, key, id, admitted) in rows {
        let mut value = config_value(2);
        value[key] = id;
        let config: GliclassConfig = serde_json::from_value(value).unwrap();
        let expected = if admitted { Ok(()) } else { Err(RuntimeFailure::UnsupportedPackage) };
        assert_eq!(config.validate(&shape(2), false, &english_tokens()), expected, "{name}");
    }
}

#[test]
fn member_text_features_is_an_optional_bool() {
    let rows: [(&str, Option<Value>, Option<bool>); 5] = [
        ("absent", None, Some(false)),
        ("true", Some(json!(true)), Some(true)),
        ("null", Some(Value::Null), None),
        ("1", Some(json!(1)), None),
        ("\"true\"", Some(json!("true")), None),
    ];
    let dir = tempfile::tempdir().unwrap();
    for (name, text_features, expected) in rows {
        let mut manifest = json!({
            "schema_version": 2, "architecture": "gliclass-finder-member-v1", "runtime": "gliclass-candle",
            "labels": ["age"], "max_labels": 1, "sequence_length": 1088, "temperature": 1.25,
            "class_token_pooling": "first"
        });
        if let Some(text_features) = text_features {
            manifest["text_features"] = text_features;
        }
        std::fs::write(dir.path().join("member_manifest.json"), serde_json::to_vec(&manifest).unwrap()).unwrap();
        let loaded = crate::gliclass_member::GliclassMemberManifest::load(dir.path(), "gliclass-candle");
        match expected {
            Some(flag) => assert_eq!(loaded.unwrap().text_features, flag, "{name}"),
            None => assert_eq!(loaded.unwrap_err(), "invalid GLiClass finder member", "{name}"),
        }
    }
}

#[test]
fn non_string_pooling_is_refused() {
    let dir = tempfile::tempdir().unwrap();
    for pooling in [
        Value::Null,
        json!(7),
        json!(true),
        json!({"first": null}),
        json!({"average": null}),
        json!({}),
    ] {
        std::fs::write(dir.path().join("member_manifest.json"), serde_json::to_vec(&json!({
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
    let member = GliclassRuntimeShape { label_capacity: 20, sequence_length: 1088, temperature: 1.44, class_token_pooling: ClassTokenPooling::Average };
    let tokens = english_tokens();
    assert!(config(20).validate(&member, false, &tokens).is_ok());
    assert_eq!(config(25).validate(&member, false, &tokens), Err(RuntimeFailure::UnsupportedPackage));
    let too_long = GliclassRuntimeShape { sequence_length: 8000, ..member };
    assert_eq!(config(20).validate(&too_long, false, &tokens), Err(RuntimeFailure::UnsupportedPackage));
}
