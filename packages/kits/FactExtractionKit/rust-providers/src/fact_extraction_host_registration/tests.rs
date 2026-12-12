//! Which packages this kit's registration loads in the mootai child.

use model_runtime_kit::{ModelAsset, ModelPackageDescriptor};

use super::core_ai_member_refusal::refuse_core_ai_member;
use super::serves::serves;

fn descriptor(architecture: &str, abi: &str, assets: &[&str]) -> ModelPackageDescriptor {
    let mut value: serde_json::Value = serde_json::from_str(r#"{"packageID":"p","checkpointRevision":"r","assets":[],"tokenizerHash":"","architecture":"","precision":"fp32","backendABI":"","adapterVersion":"a","supportedTaskKinds":["classification"],"languages":["en"],"inputLimit":512,"outputLimit":0,"installedBytes":1,"estimatedPeakBytes":1}"#).unwrap();
    value["architecture"] = serde_json::json!(architecture);
    value["backendABI"] = serde_json::json!(abi);
    let mut descriptor: ModelPackageDescriptor = serde_json::from_value(value).unwrap();
    descriptor.assets = assets.iter().map(|name| ModelAsset::new(*name, format!("/m/{name}"), "0", 1)).collect();
    descriptor
}

fn member_in(directory: &std::path::Path, assets: &[&str]) -> ModelPackageDescriptor {
    let mut member = descriptor("arctic-finder-member-v1", "arctic-finder-member-v1", &[]);
    member.assets = assets.iter()
        .map(|name| ModelAsset::new(*name, directory.join(name).to_string_lossy().into_owned(), "0", 1)).collect();
    member
}

/// A judge by its ABI, the Arctic member and selector, and GLiClass only with
/// a member manifest; LLMLingua (ModelRuntimeKit's own registration) and the
/// Tiny are not this registration's.
#[test]
fn the_registration_matches_this_kits_packages() {
    let rows = [
        (descriptor("bonsai-heads-v1", "fact-judge-v1", &[]), true),
        (descriptor("arctic-finder-member-v1", "arctic-finder-member-v1", &["member_manifest.json"]), true),
        (descriptor("arctic-cls-multihead-v1", "x", &["selector_manifest.json"]), true),
        (descriptor("gliclass-candle", "candle-gliclass-v1", &["model.safetensors", "member_manifest.json"]), true),
        (descriptor("gliclass-candle", "candle-gliclass-v1", &["model.safetensors", "config.json"]), false),
        (descriptor("llmlingua2-mbert-onnx", "onnx-llmlingua2-token-scores-v2", &[]), false),
        (descriptor("nuextract-candle-tiny", "nuextract-worker-v3", &[]), false),
    ];
    for (descriptor, expected) in rows {
        assert_eq!(serves(&descriptor), expected, "{} {} {:?}", descriptor.architecture, descriptor.backend_abi,
            descriptor.assets.iter().map(|a| &a.name).collect::<Vec<_>>());
    }
}

/// A member folder holding the Core AI asset is refused by name before the
/// candle load; the candle form, and a descriptor with no member manifest
/// (the Arctic load's asset mismatch), pass.
#[test]
fn a_core_ai_member_folder_is_refused_by_name() {
    let core_ai = tempfile::tempdir().unwrap();
    std::fs::write(core_ai.path().join("member_manifest.json"), "{}").unwrap();
    std::fs::write(core_ai.path().join("selector.aimodel"), "").unwrap();
    let candle = tempfile::tempdir().unwrap();
    std::fs::write(candle.path().join("member_manifest.json"), "{}").unwrap();
    std::fs::write(candle.path().join("model.safetensors"), "").unwrap();
    let refusal = "arctic finder member is the Core AI form (selector.aimodel); this port does not run it (Swift on coreai only)";
    let rows = [
        ("core ai form", member_in(core_ai.path(), &["member_manifest.json", "selector.aimodel"]), Err(refusal.to_owned())),
        ("candle form", member_in(candle.path(), &["member_manifest.json", "model.safetensors"]), Ok(())),
        ("no member manifest", member_in(core_ai.path(), &["selector.aimodel"]), Ok(())),
    ];
    for (case, member, expected) in rows {
        assert_eq!(refuse_core_ai_member(&member), expected, "{case}");
    }
}
