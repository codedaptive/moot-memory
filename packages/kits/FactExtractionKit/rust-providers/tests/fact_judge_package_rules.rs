//! The Bonsai judge package rules (`fact_judge_package`), which hold with or
//! without the `candle` feature: a wrong runtime, architecture, prompt format,
//! role map, path, template digest or `max_tokens` (missing, out of 1...2047,
//! or not an integer literal) is refused with its reason, the stub takes no
//! runtime, files or `max_tokens`, and a package that passes every rule loads.
//! With `candle` it is refused on the judge's first call when its files are not a
//! model; without `candle` it is refused at load, because the build has no candle
//! runtime. The Swift twin is
//! `BonsaiJudgeConformanceTests.bonsaiPackageRefusals`.

use fact_extraction_kit_providers::FactJudgePackage;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};

/// A package directory with `files` (relative path → bytes) and a manifest
/// built from `manifest` over them, `files_sha256` covering every file.
pub(super) fn package(files: &[(&str, &[u8])], manifest: Value) -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    let mut pins = serde_json::Map::new();
    for (path, bytes) in files {
        let full = dir.path().join(path);
        std::fs::create_dir_all(full.parent().unwrap()).unwrap();
        std::fs::write(&full, bytes).unwrap();
        pins.insert(path.to_string(), json!(format!("{:x}", Sha256::digest(bytes))));
    }
    let mut manifest = manifest;
    manifest["files_sha256"] = Value::Object(pins);
    std::fs::write(dir.path().join("judge_manifest.json"), serde_json::to_vec(&manifest).unwrap()).unwrap();
    dir
}

const DIGEST: &str = "c4236ef2b29fcc514254f2f9c27210b20ab6f59720475dd5e1b7cc84f5d9c4bf";
const HEADS_FILES: [(&str, &[u8]); 3] = [("model.gguf", b"gguf"), ("heads.safetensors", b"heads"), ("tokenizer.json", b"{}")];

fn heads_manifest() -> Value {
    json!({"schema_version": 2, "architecture": "bonsai-heads-v1", "runtime": "candle",
           "prompt_format": "bonsai-heads-claim-v1", "template_sha256": DIGEST,
           "files": {"base": "model.gguf", "heads": "heads.safetensors", "tokenizer": "tokenizer.json"}, "max_tokens": 1024})
}

fn refusal(files: &[(&str, &[u8])], manifest: Value) -> String {
    let dir = package(files, manifest);
    match FactJudgePackage::load(dir.path(), DIGEST) {
        Ok(_) => panic!("the package loaded"),
        Err(error) => error.to_string(),
    }
}

#[test]
fn a_bonsai_package_for_another_runtime_or_with_bad_fields_is_refused_with_its_reason() {
    let with = |key: &str, value: Value| {
        let mut m = heads_manifest();
        m[key] = value;
        m
    };
    let without = |key: &str| {
        let mut m = heads_manifest();
        m.as_object_mut().unwrap().remove(key);
        m
    };
    let cases: Vec<(Value, &str)> = vec![
        (with("runtime", json!("coreai")), "judge package is for the coreai runtime; this port runs candle"),
        (with("runtime", json!("onnx")), "judge package is for the onnx runtime; this port runs candle"),
        (with("runtime", json!("mlx")), "unsupported judge runtime"),
        (without("runtime"), "judge package names no runtime"),
        (with("architecture", json!("laya-judge-v1")), "unsupported judge architecture"),
        (with("prompt_format", json!("bonsai-lora-chat-v1")), "judge prompt_format is not the architecture's own"),
        (with("prompt_format", json!("")), "judge prompt_format is empty"),
        (without("files"), "judge package names no files"),
        (with("files", json!({"base": "model.gguf", "tokenizer": "tokenizer.json"})), "judge files name the wrong roles"),
        (with("files", json!({"base": "model.gguf", "heads": "heads.safetensors", "tokenizer": "tokenizer.json", "adapter": "x"})),
         "judge files name the wrong roles"),
        (with("files", json!({"base": "../model.gguf", "heads": "heads.safetensors", "tokenizer": "tokenizer.json"})),
         "judge files name an invalid path"),
        (with("files", json!({"base": "/model.gguf", "heads": "heads.safetensors", "tokenizer": "tokenizer.json"})),
         "judge files name an invalid path"),
        (with("files", json!({"base": "./model.gguf", "heads": "heads.safetensors", "tokenizer": "tokenizer.json"})),
         "judge files name an invalid path"),
        (with("files", json!({"base": "other.gguf", "heads": "heads.safetensors", "tokenizer": "tokenizer.json"})),
         "judge files name a file files_sha256 does not pin"),
        (with("template_sha256", json!("another-library")), "judge template_sha256 differs from the selector library digest"),
        (without("max_tokens"), "judge package names no max_tokens"),
        (with("max_tokens", json!(0)), "judge max_tokens is outside 1...2047"),
        (with("max_tokens", json!(2048)), "judge max_tokens is outside 1...2047"),
        (with("max_tokens", json!(-1)), "judge max_tokens is outside 1...2047"),
        (with("max_tokens", json!(10.5)), "judge manifest is invalid"),
        // An integral float is not an integer literal: refused in both ports.
        (with("max_tokens", json!(1024.0)), "judge manifest is invalid"),
        // `schema_version` reads by the same rule in both ports: a float token is
        // invalid; a negative or over-range integer is an unsupported version.
        (with("schema_version", json!(2.0)), "judge manifest is invalid"),
        (with("schema_version", json!(-1)), "unsupported judge manifest schema_version"),
        (with("schema_version", json!(4294967298u64)), "unsupported judge manifest schema_version"),
    ];
    for (manifest, reason) in cases {
        let error = refusal(&HEADS_FILES, manifest.clone());
        assert!(error.ends_with(reason), "{manifest}: {error}");
    }
    // A LoRA package names an adapter, not heads.
    let lora = json!({"schema_version": 2, "architecture": "bonsai-lora-v1", "runtime": "candle",
        "prompt_format": "bonsai-lora-chat-v1", "template_sha256": DIGEST, "max_tokens": 1024,
        "files": {"base": "model.gguf", "heads": "heads.safetensors", "tokenizer": "tokenizer.json"}});
    assert!(refusal(&HEADS_FILES, lora).ends_with("judge files name the wrong roles"));
    // The stub takes no runtime, files or max_tokens.
    let table: &[u8] = br#"{"default_confidence": 0.5, "entries": []}"#;
    for (key, value) in [("runtime", json!("candle")), ("max_tokens", json!(1024))] {
        let mut stub = json!({"schema_version": 2, "architecture": "stub-judge-v1",
            "prompt_format": "judge-prompt-v1", "template_sha256": DIGEST});
        stub[key] = value;
        assert!(refusal(&[("stub_judge_table.json", table)], stub).ends_with("the stub judge takes no runtime, files or max_tokens"));
    }
}

/// Every manifest and file rule holds; the GGUF is four bytes. Reading the
/// package loads no model, so it is refused on the judge's first call, as the
/// Swift judge refuses assets that do not compile then.
#[cfg(feature = "candle")]
#[test]
fn a_valid_bonsai_manifest_over_files_that_are_not_a_model_is_refused_on_the_first_call() {
    // slow: parses the real 11.4 MB vendored Bonsai tokenizer at package read and again on each first-call compute-ladder rung before refusing the stand-in heads file.
    // Two parses on Linux (package + CPU); three on macOS (package + GPU + CPU) when Metal is available, otherwise two.
    let tokenizer = std::fs::read(std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../Tests/Conformance/bonsai_tokenizer_v1.json")).unwrap();
    let files = [("model.gguf", &b"gguf"[..]), ("heads.safetensors", b"heads"), ("tokenizer.json", &tokenizer)];
    let dir = package(&files, heads_manifest());
    let package = FactJudgePackage::load(dir.path(), DIGEST).expect("reading the package loads no model");
    let candidate = fact_extraction_kit::FactJudgeCandidate { template: "t".into(), variant: None, fields: Default::default() };
    let error = package.judge.judge(&candidate, "span", &fact_extraction_kit::FactSourceAccess::LOCAL_ONLY).unwrap_err().to_string();
    assert!(error.starts_with("invalid request: bonsai judge:"), "{error}");
}

#[cfg(not(feature = "candle"))]
#[test]
fn a_valid_bonsai_manifest_is_refused_by_a_build_without_candle() {
    let error = refusal(&HEADS_FILES, heads_manifest());
    assert!(error.ends_with("this build has no candle runtime for a model judge"), "{error}");
}

/// A tokenizer an author wrote to break the loader: an id outside Int32 (the
/// Swift twin's input), a negative id, and two tokens sharing one id. Each is
/// refused as an invalid tokenizer; the tokenizer is read before the model, so
/// the reason is the tokenizer's, not the stand-in GGUF's.
#[cfg(feature = "candle")]
#[test]
fn a_hostile_tokenizer_refuses_the_package() {
    for tokenizer in [
        &br#"{"model":{"type":"BPE","vocab":{"a":3000000000},"merges":[]}}"#[..],
        br#"{"model":{"type":"BPE","vocab":{"a":-1},"merges":[]}}"#,
        br#"{"model":{"type":"BPE","vocab":{"a":0,"b":0},"merges":[]}}"#,
    ] {
        let files = [("model.gguf", &b"gguf"[..]), ("heads.safetensors", b"heads"), ("tokenizer.json", tokenizer)];
        let error = refusal(&files, heads_manifest());
        assert!(error.ends_with("bonsai judge: the tokenizer is invalid"), "{error}");
    }
}

/// A manifest that is not well formed for both parsers, or repeats a key, names that refusal first, whatever
/// else is wrong (here a schema 3): the load runs `FactJudgeDefaults` before the struct decode, as activation
/// reads the manifest, so both ports name the same rule. Swift: `aJudgeManifestNotWellFormedIsRefusedFirst`.
#[test]
fn a_judge_manifest_not_well_formed_is_refused_first() {
    let mut schema3 = heads_manifest();
    schema3["schema_version"] = json!(3);
    assert!(refusal(&HEADS_FILES, schema3.clone()).contains("unsupported judge manifest schema_version"));
    let dir = package(&HEADS_FILES, schema3);
    let path = dir.path().join("judge_manifest.json");
    let bytes = std::fs::read(&path).unwrap();
    std::fs::write(&path, [&[0xEF, 0xBB, 0xBF][..], &bytes].concat()).unwrap();
    let error = FactJudgePackage::load(dir.path(), DIGEST).err().expect("refused").to_string();
    assert!(error.contains("judge manifest is invalid"), "{error}");
}
