use super::*;
use crate::fact_judge_package::{FactJudgePackage, JUDGE_MANIFEST_NAME};
use fact_extraction_kit::{FactExtractionError, FactJudge, FactJudgeCandidate, FactSourceAccess};
use model_runtime_kit::{ModelPackageDescriptor, ModelRuntimeBackend, ModelRuntimeManager, RuntimeFailure};
use std::collections::BTreeMap;
use std::sync::Arc;
use model_runtime_kit::{ModelRuntimeBackendFactory, RuntimeHostPolicy};
use sha2::{Digest, Sha256};

struct JudgeFactory(Arc<FactJudgeBackendRegistry>);
impl ModelRuntimeBackendFactory for JudgeFactory {
    fn load(&self, descriptor: &ModelPackageDescriptor) -> Result<Box<dyn ModelRuntimeBackend>, RuntimeFailure> {
        self.0.backend(descriptor)
    }
}

/// A stub judge package: every candidate at 0.25, `sea` at 0.75. Its manifest
/// names `digest` as its `template_sha256`, and `load` expects that same digest.
fn stub_package(root: &std::path::Path, digest: &str) -> FactJudgePackage {
    std::fs::create_dir_all(root).unwrap();
    let table = br#"{"default_confidence":0.25,"entries":[{"template":"sea","fields":{},"confidence":0.75}]}"#;
    std::fs::write(root.join(crate::fact_judge_package::STUB_JUDGE_TABLE_NAME), table).unwrap();
    let manifest = serde_json::json!({"schema_version":2,"architecture":"stub-judge-v1","prompt_format":"stub",
        "template_sha256":digest,"files_sha256":{"stub_judge_table.json":format!("{:x}", Sha256::digest(table))}});
    std::fs::write(root.join(JUDGE_MANIFEST_NAME), serde_json::to_vec(&manifest).unwrap()).unwrap();
    FactJudgePackage::load(root, digest).unwrap()
}

struct FailingLoadFactory(RuntimeFailure);
impl ModelRuntimeBackendFactory for FailingLoadFactory {
    fn load(&self, _: &ModelPackageDescriptor) -> Result<Box<dyn ModelRuntimeBackend>, RuntimeFailure> {
        Err(self.0.clone())
    }
}

fn assert_judge_load_failure(failure: RuntimeFailure, expected: FactExtractionError) {
    let root = std::env::temp_dir().join(format!("judge-load-failure-{}", uuid::Uuid::new_v4()));
    let package = stub_package(&root, "t");
    let descriptor = descriptor(&package).unwrap();
    let manager = Arc::new(ModelRuntimeManager::new(1 << 30, RuntimeHostPolicy::Inline,
        Arc::new(FailingLoadFactory(failure)), 60_000));
    let judge = RuntimeFactJudge::new(descriptor, manager, "test".into());
    let candidate = FactJudgeCandidate { template: "sea".into(), variant: None, fields: BTreeMap::new() };
    assert_eq!(judge.score(&candidate, "span").as_ref(), Err(&expected));
    assert_eq!(judge.judge(&candidate, "span", &FactSourceAccess::LOCAL_ONLY).as_ref(), Err(&expected));
    std::fs::remove_dir_all(root).unwrap();
}

/// Swift twin: `judgeLoadFailureRetainsCategory`.
#[test]
fn judge_load_failure_retains_category() {
    let cases = [
        (RuntimeFailure::AssetMismatch,
         FactExtractionError::InferenceFailed("judge model: assetMismatch".into())),
        (RuntimeFailure::UnsupportedPackage,
         FactExtractionError::InferenceFailed("judge model: unsupportedPackage".into())),
        (RuntimeFailure::InferenceFailed,
         FactExtractionError::InferenceFailed("judge model: inferenceFailed".into())),
        (RuntimeFailure::UnavailableBackend,
         FactExtractionError::Unavailable("judge model: unavailableBackend".into())),
    ];
    for (failure, expected) in cases {
        assert_judge_load_failure(failure, expected);
    }
}

/// Swift twin: `FactJudgeRuntimeTests` "a judge scores through the runtime".
#[test]
fn a_judge_scores_through_the_runtime_and_loads_again_after_an_idle_unload() {
    let root = std::env::temp_dir().join(format!("judge-runtime-{}", uuid::Uuid::new_v4()));
    let package = stub_package(&root, "t");
    let descriptor = descriptor(&package).unwrap();
    assert_eq!(descriptor.estimated_peak_bytes, descriptor.installed_bytes, "a stub is charged its installed bytes");
    assert_eq!(descriptor.assets.iter().map(|a| a.name.as_str()).collect::<Vec<_>>(),
        ["judge/judge_manifest.json", "judge/stub_judge_table.json"]);
    assert_eq!(descriptor.backend_abi, BACKEND_ABI);
    let registry = Arc::new(FactJudgeBackendRegistry::new());
    registry.register(package, &descriptor.package_id);
    let manager = Arc::new(ModelRuntimeManager::new(1 << 30, RuntimeHostPolicy::Inline, Arc::new(JudgeFactory(registry.clone())), 60_000));
    let judge = RuntimeFactJudge::new(descriptor.clone(), manager.clone(), "test".into());
    let sea = FactJudgeCandidate { template: "sea".into(), variant: None, fields: BTreeMap::new() };
    let other = FactJudgeCandidate { template: "other".into(), variant: Some("v".into()), fields: BTreeMap::from([("a".into(), "b".into())]) };
    assert_eq!(judge.score(&sea, "span").unwrap(), 0.75);
    assert_eq!(judge.score(&other, "span").unwrap(), 0.25);
    manager.release_idle(i64::MAX / 2);
    assert_eq!(judge.score(&sea, "span").unwrap(), 0.75, "an unloaded judge loads again from its loader");
    // Released at once when idle, and loaded again by the next score.
    judge.release_model();
    assert!(!manager.status(0).loaded_packages.contains(&descriptor.package_id));
    assert!(!manager.unload_if_idle(&descriptor.package_id), "nothing loaded: nothing to unload");
    assert_eq!(judge.score(&sea, "span").unwrap(), 0.75);
    let small = RuntimeFactJudge::new(descriptor.clone(),
        Arc::new(ModelRuntimeManager::new(1, RuntimeHostPolicy::Inline, Arc::new(JudgeFactory(registry)), 60_000)), "test".into());
    assert_eq!(small.score(&sea, "span"), Err(FactExtractionError::Unavailable("judge model: resourceDenied".into())));
    let _ = std::fs::remove_dir_all(&root);
}

/// Swift twin: FactJudgeRuntimeTests "the registry keeps each judge's template digest".
#[test]
fn the_registry_keeps_each_judges_template_digest() {
    let root = std::env::temp_dir().join(format!("judge-runtime-{}", uuid::Uuid::new_v4()));
    let package = stub_package(&root, "t");
    let descriptor = descriptor(&package).unwrap();
    let registry = FactJudgeBackendRegistry::new();
    registry.register(package, &descriptor.package_id);
    assert_eq!(registry.judge_template_sha256(&descriptor), Some("t".to_string()));
    let mut unregistered = descriptor.clone();
    unregistered.package_id = "unregistered".into();
    assert_eq!(registry.judge_template_sha256(&unregistered), None);
    // A later registration under the same id replaces the earlier digest.
    let replacement_root = std::env::temp_dir().join(format!("judge-runtime-{}", uuid::Uuid::new_v4()));
    let replacement = stub_package(&replacement_root, "u");
    registry.register(replacement, &descriptor.package_id);
    assert_eq!(registry.judge_template_sha256(&descriptor), Some("u".to_string()));
    let _ = std::fs::remove_dir_all(&root);
    let _ = std::fs::remove_dir_all(&replacement_root);
}
