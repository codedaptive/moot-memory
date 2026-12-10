use fact_extraction_kit::FactExtractionError;
use fact_extraction_kit_providers::FactJudgePackage;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};

const DIGEST: &str = "c4236ef2b29fcc514254f2f9c27210b20ab6f59720475dd5e1b7cc84f5d9c4bf";
const CHIP_REFUSAL: &str = "judge manifest start_chip must be gpu, neural_engine or cpu";

fn package(mut manifest: Value, files: &[(&str, &[u8])]) -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    let mut pins = serde_json::Map::new();
    for (name, bytes) in files {
        std::fs::write(dir.path().join(name), bytes).unwrap();
        pins.insert((*name).into(), json!(format!("{:x}", Sha256::digest(bytes))));
    }
    manifest["files_sha256"] = Value::Object(pins);
    std::fs::write(dir.path().join("judge_manifest.json"), serde_json::to_vec(&manifest).unwrap()).unwrap();
    dir
}

fn cross_encoder(chip: Option<&str>) -> tempfile::TempDir {
    let mut manifest = json!({"schema_version":2, "architecture":"cross-encoder-judge-v1", "runtime":"onnx",
        "prompt_format":"cross-encoder-nli-chunkmax-v2", "template_sha256":DIGEST,
        "files":{"model":"model.onnx", "tokenizer":"tokenizer.json"}, "max_tokens":512});
    if let Some(chip) = chip { manifest["start_chip"] = json!(chip); }
    let tokenizer = std::fs::read(std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../Tests/Conformance/cross_encoder_tokenizer_v1.json")).unwrap();
    package(manifest, &[("model.onnx", b"dummy"), ("tokenizer.json", &tokenizer)])
}

fn refusal(dir: &tempfile::TempDir) -> Option<String> {
    match FactJudgePackage::load(dir.path(), DIGEST) {
        Ok(_) => None,
        Err(FactExtractionError::InvalidRequest(reason)) => Some(reason),
        Err(other) => panic!("unexpected error: {other:?}"),
    }
}

#[test]
fn invalid_chip_is_refused() {
    assert_eq!(refusal(&cross_encoder(Some("tpu"))).as_deref(), Some(CHIP_REFUSAL));
}

#[test]
fn valid_chip_loads() {
    for chip in [Some("gpu"), Some("neural_engine"), Some("cpu"), None] {
        assert_eq!(refusal(&cross_encoder(chip)), None, "{chip:?}");
    }
}

#[test]
fn bonsai_invalid_chip_is_refused_before_file_verification() {
    for (architecture, prompt, roles) in [
        ("bonsai-heads-v1", "bonsai-heads-claim-v1", json!({"base":"base.bin", "heads":"heads.bin", "tokenizer":"tokenizer.json"})),
        ("bonsai-lora-v1", "bonsai-lora-chat-v1", json!({"adapter":"adapter.bin", "base":"base.bin", "tokenizer":"tokenizer.json"})),
    ] {
        let dir = tempfile::tempdir().unwrap();
        let mut pins = serde_json::Map::new();
        for path in roles.as_object().unwrap().values() {
            pins.insert(path.as_str().unwrap().into(), json!("0000000000000000000000000000000000000000000000000000000000000000"));
        }
        let manifest = json!({"schema_version":2, "architecture":architecture, "runtime":"candle",
            "prompt_format":prompt, "template_sha256":DIGEST, "max_tokens":1024,
            "files":roles, "files_sha256":pins, "start_chip":"tpu"});
        std::fs::write(dir.path().join("judge_manifest.json"), serde_json::to_vec(&manifest).unwrap()).unwrap();
        assert_eq!(refusal(&dir).as_deref(), Some(CHIP_REFUSAL), "{architecture}");
    }
}

#[test]
fn stub_ignores_invalid_start_chip() {
    let manifest = json!({"schema_version":2, "architecture":"stub-judge-v1",
        "prompt_format":"stub", "template_sha256":DIGEST, "start_chip":"tpu"});
    let dir = package(manifest, &[("stub_judge_table.json", br#"{"default_confidence":0.5,"entries":[]}"#)]);
    assert_eq!(refusal(&dir), None);
}
