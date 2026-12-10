//! Smoke test of a real exported GLiClass finder member (`gliclass-candle`)
//! against the lab's reference scores. Ignored by default; run with
//! `MOOT_GLICLASS_FINDER_MEMBER` naming the member directory (a GLiClass
//! member subdirectory of an exported `kgf-finders-v2` package, the export's
//! `candle/`, whose parent holds the package) and `--ignored`.
//! `reference.json` is read from the member directory or, as the lab's export
//! writes it, from the package directory. The Swift twin is
//! `Tests/FactExtractionKitTests/GliclassSelectorExportParityTests.swift` on
//! `coreai/`.
//!
//! The package loads through `FactFinderPackage`; the member loads through the
//! product path: `GliclassRuntimeBackendFactory` (the member manifest's label
//! capacity, sequence length and temperature) behind `FactFinderSelector`'s
//! GLiClass requests (the finder's label texts in canonical order, the span
//! `<<`-rewritten). Every label's probability must be within 0.01 of the
//! reference, and the product's prompt ids for every span must equal the
//! lab's `input_ids`.

use fact_extraction_kit_providers::gliclass_runtime::{
    classification_windows, load_prompt_tokenizer, prompt_ids, GliclassRuntimeBackendFactory,
};
use fact_extraction_kit_providers::gliclass_member::rewrite_source;
use fact_extraction_kit_providers::FactFinderPackage;
use model_runtime_kit::{
    ClassificationRequest, ModelAsset, ModelPackageDescriptor, ModelRuntimeBackend, ModelRuntimeBackendFactory,
};
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::{
    path::{Path, PathBuf},
    sync::{atomic::AtomicBool, Arc, Mutex},
};

/// The largest accepted |product - reference| per label probability: the
/// reference is the unexported fp32 PyTorch model, so the candle port is held
/// to the plan's 0.01 round-trip bound, not bit equality.
const TOLERANCE: f64 = 0.01;

#[derive(Deserialize)]
struct Reference {
    labels: Vec<String>,
    temperature: f64,
    length: usize,
    spans: Vec<Span>,
}
#[derive(Deserialize)]
struct Span {
    row_id: String,
    span_index: usize,
    text: String,
    input_ids: Vec<u32>,
    probabilities: Vec<f64>,
}

fn reference(package: &Path) -> Reference {
    let local = package.join("reference.json");
    let path = if local.exists() { local } else { package.parent().expect("package parent").join("reference.json") };
    serde_json::from_slice(&std::fs::read(path).expect("reference.json")).expect("reference shape")
}

fn asset(name: &str, path: &Path) -> ModelAsset {
    let bytes = std::fs::read(path).expect("package file");
    let sha: String = Sha256::digest(&bytes).iter().map(|b| format!("{b:02x}")).collect();
    ModelAsset::new(name, path.to_str().expect("UTF-8 path"), sha, bytes.len() as i64)
}

/// The `gliclass-candle` descriptor over every file the member holds, as
/// AriaMcpKit's `fact_finders_runtime::descriptor` lists them (that
/// builder is private to AriaMcpKit, which depends on this crate).
fn descriptor(directory: &Path) -> ModelPackageDescriptor {
    let mut assets: Vec<ModelAsset> = ["model.safetensors", "tokenizer.json", "config.json", "member_manifest.json"]
        .iter()
        .map(|name| asset(name, &directory.join(name)))
        .collect();
    assets.sort_by(|a, b| a.name.cmp(&b.name));
    let installed: i64 = assets.iter().map(|a| a.bytes).sum();
    let sha = |name: &str| assets.iter().find(|a| a.name == name).unwrap().sha256.clone();
    let mut descriptor = ModelPackageDescriptor {
        package_id: String::new(),
        checkpoint_revision: sha("model.safetensors"),
        tokenizer_hash: sha("tokenizer.json"),
        assets,
        architecture: "gliclass-candle".into(),
        precision: "fp32".into(),
        backend_abi: "candle-gliclass-v1".into(),
        adapter_version: "kgf-finders-selected-tiny-v2".into(),
        supported_task_kinds: ["classification".into()].into(),
        languages: ["en".into()].into(),
        input_limit: 64 * 1024,
        output_limit: 0,
        installed_bytes: installed,
        estimated_peak_bytes: installed * 3 + 128 * 1024 * 1024,
    };
    descriptor.package_id = descriptor.derived_package_id().unwrap();
    descriptor.validate_identity().expect("descriptor identity");
    descriptor
}

#[test]
#[ignore = "requires MOOT_GLICLASS_FINDER_MEMBER naming a GLiClass member of an exported gliclass-candle finder package"]
fn exported_gliclass_finder_member_forward_parity() {
    let directory = PathBuf::from(std::env::var("MOOT_GLICLASS_FINDER_MEMBER").expect("member directory"));
    let reference = reference(&directory);
    let package = FactFinderPackage::load(directory.parent().expect("package directory"), "gliclass-candle", None).expect("valid package");
    let members = package.members();
    let member = members.iter().find(|m| m.seed.directory == directory).expect("the member belongs to a variant");
    let finder = member.finder;
    let manifest = member.seed.gliclass.as_ref().expect("GLiClass member");
    assert_eq!(reference.labels, manifest.labels);
    assert_eq!(reference.temperature, manifest.temperature);
    assert_eq!(reference.length, manifest.sequence_length);

    let descriptor = descriptor(&directory);
    let backend: Arc<Mutex<Box<dyn ModelRuntimeBackend>>> =
        Arc::new(Mutex::new(GliclassRuntimeBackendFactory::default().load(&descriptor).expect("member loads")));
    // The ids `GliclassRuntimeBackend::classify` builds from the finders' request.
    let tokenizer = load_prompt_tokenizer(&directory.join("tokenizer.json")).unwrap();
    let label_texts: Vec<String> = finder.gliclass_labels().into_iter().map(|label| label.text).collect();

    let (mut worst, mut worst_span, mut worst_label) = (0.0f64, String::new(), String::new());
    let mut longest = 0usize;
    let (mut id_mismatches, mut over_tolerance) = (Vec::new(), Vec::new());
    for span in &reference.spans {
        let name = format!("{}#{}", span.row_id, span.span_index);
        let (ids, special) = prompt_ids(&tokenizer, &label_texts, &rewrite_source(&span.text)).unwrap();
        let windows = classification_windows(&ids, &special, manifest.sequence_length).unwrap().len();
        longest = longest.max(ids.len());
        if ids != span.input_ids {
            let first = ids.iter().zip(&span.input_ids).position(|(a, b)| a != b).unwrap_or(ids.len().min(span.input_ids.len()));
            id_mismatches.push(format!("{name}: product {} ids, lab {}, first difference at {first}", ids.len(), span.input_ids.len()));
        }
        let request = ClassificationRequest {
            request_id: uuid::Uuid::new_v4(),
            text: rewrite_source(&span.text),
            labels: finder.gliclass_labels(),
            multi_label: true,
            task_recipe: "kgf-finders-v2".into(),
            limit: finder.labels.len(),
            deadline_millis: model_runtime_kit::now_millis().saturating_add(60_000),
        };
        let response = backend.lock().unwrap().classify(&request, &AtomicBool::new(false)).expect("span scores");
        let scores: std::collections::BTreeMap<String, f64> =
            response.scores.into_iter().map(|s| (s.label_id, s.value)).collect();
        let (mut span_worst, mut span_label) = (0.0f64, String::new());
        for (label, expected) in manifest.labels.iter().zip(&span.probabilities) {
            let observed = scores[label];
            let difference = (observed - expected).abs();
            if difference > span_worst {
                (span_worst, span_label) = (difference, label.clone());
            }
            if difference > TOLERANCE {
                over_tolerance.push(format!("{name}/{label}: product {observed}, lab {expected}"));
            }
        }
        if span_worst > worst {
            (worst, worst_span, worst_label) = (span_worst, name.clone(), span_label.clone());
        }
        println!("gliclass-parity candle span={name} tokens={} windows={windows} max_abs_diff={span_worst} label={span_label}", ids.len());
    }
    backend.lock().unwrap().unload();
    println!(
        "gliclass-parity candle spans={} labels={} max_abs_diff={worst} worst_span={worst_span} worst_label={worst_label} longest_prompt_tokens={longest} id_mismatches={} over_tolerance={}",
        reference.spans.len(), manifest.labels.len(), id_mismatches.len(), over_tolerance.len()
    );
    assert!(id_mismatches.is_empty(), "{id_mismatches:#?}");
    assert!(over_tolerance.is_empty(), "{over_tolerance:#?}");
}
