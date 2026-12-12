use fact_extraction_kit_providers::gliclass_runtime::{
    classification_windows, load_prompt_tokenizer, prompt_ids, GliclassRuntimeBackendFactory, PromptTokens,
};
use fact_extraction_kit_providers::gliclass_member::rewrite_source;
use fact_extraction_kit_providers::{FactFinderPackage, GliclassMemberManifest};
use model_runtime_kit::{
    ClassificationRequest, ModelAsset, ModelPackageDescriptor, ModelRuntimeBackend, ModelRuntimeBackendFactory,
};
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::{
    path::{Path, PathBuf},
    sync::{atomic::AtomicBool, Arc, Mutex},
};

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
    text: String,
    input_ids: Vec<u32>,
    probabilities: Vec<f64>,
}

struct Expected {
    name: String,
    text: String,
    input_ids: Option<Vec<u32>>,
    probabilities: Vec<f64>,
}

struct Loaded {
    form: &'static str,
    path: PathBuf,
    spans: Vec<Expected>,
}

fn reference(member: &Path, finder: &str, variant: &str, manifest: &GliclassMemberManifest) -> Loaded {
    let package = member.parent().expect("package directory");
    if let Some(path) = [member.join("reference.json"), package.join("reference.json")].into_iter().find(|path| path.exists()) {
        return lab_reference(path, manifest);
    }
    let path = package.parent().expect("package parent").join("router_reference.json");
    assert!(path.exists(), "no reference: neither {}/reference.json, {}/reference.json nor {} exists", member.display(), package.display(), path.display());
    router_reference(path, finder, variant, manifest)
}

fn lab_reference(path: PathBuf, manifest: &GliclassMemberManifest) -> Loaded {
    let reference: Reference = serde_json::from_slice(&std::fs::read(&path).expect("reference.json")).expect("reference shape");
    assert_eq!(reference.labels, manifest.labels);
    assert_eq!(reference.temperature, manifest.temperature);
    assert_eq!(reference.length, manifest.sequence_length);
    let spans = reference.spans.into_iter().enumerate().map(|(index, span)| Expected {
        name: format!("span#{index}"),
        text: span.text,
        input_ids: Some(span.input_ids),
        probabilities: span.probabilities,
    });
    Loaded { form: "lab", path, spans: spans.collect() }
}

fn router_reference(path: PathBuf, finder: &str, variant: &str, manifest: &GliclassMemberManifest) -> Loaded {
    let reference: serde_json::Value = serde_json::from_slice(&std::fs::read(&path).expect("router_reference.json")).expect("router reference JSON");
    let spans = reference["spans"].as_array().expect("router reference spans").iter().map(|span| {
        let row = span["row_id"].as_str().expect("row_id");
        let by_label = &span["groups"][finder]["probabilities"][variant];
        let probabilities = manifest.labels.iter().map(|label| by_label[label.as_str()].as_f64()
            .unwrap_or_else(|| panic!("{row}: no probability at groups.{finder}.probabilities.{variant}.{label}"))).collect();
        Expected {
            name: format!("{row}#{}", span["span_index"]),
            text: span["text"].as_str().unwrap_or_else(|| panic!("{row}: no text")).to_owned(),
            input_ids: None,
            probabilities,
        }
    });
    Loaded { form: "router", path, spans: spans.collect() }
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
    let package = FactFinderPackage::load(directory.parent().expect("package directory"), "gliclass-candle", None).expect("valid package");
    let members = package.members();
    let member = members.iter().find(|m| m.seed.directory == directory).expect("the member belongs to a variant");
    let finder = member.finder;
    let manifest = member.seed.gliclass.as_ref().expect("GLiClass member");

    let descriptor = descriptor(&directory);
    let backend: Arc<Mutex<Box<dyn ModelRuntimeBackend>>> =
        Arc::new(Mutex::new(GliclassRuntimeBackendFactory::default().load(&descriptor).expect("member loads")));
    let reference = reference(&directory, &finder.name, &member.variant.id, manifest);
    let tokenizer = load_prompt_tokenizer(&directory.join("tokenizer.json")).unwrap();
    let tokens = PromptTokens::read(&tokenizer).unwrap();
    let label_texts: Vec<String> = finder.gliclass_labels().into_iter().map(|label| label.text).collect();

    let (mut worst, mut worst_span, mut worst_label) = (0.0f64, String::new(), String::new());
    let mut longest = 0usize;
    let (mut id_mismatches, mut over_tolerance) = (Vec::new(), Vec::new());
    let (mut scored, mut over_length) = (0usize, 0usize);
    for span in &reference.spans {
        let name = &span.name;
        let (ids, special) = prompt_ids(&tokenizer, &label_texts, &rewrite_source(&span.text)).unwrap();
        longest = longest.max(ids.len());
        if reference.form == "router" && ids.len() > manifest.sequence_length {
            over_length += 1;
            continue;
        }
        let windows = classification_windows(&ids, &special, manifest.sequence_length, tokens.separator).unwrap().len();
        if let Some(lab_ids) = span.input_ids.as_ref().filter(|lab_ids| **lab_ids != ids) {
            let first = ids.iter().zip(lab_ids).position(|(a, b)| a != b).unwrap_or(ids.len().min(lab_ids.len()));
            id_mismatches.push(format!("{name}: product {} ids, lab {}, first difference at {first}", ids.len(), lab_ids.len()));
        }
        scored += 1;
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
        "gliclass-parity candle reference={} reference_path={} package={} text_features={} spans_scored={scored} over_length={over_length} labels={} max_abs_diff={worst} within_tolerance={} worst_span={worst_span} worst_label={worst_label} longest_prompt_tokens={longest} id_mismatches={} over_tolerance={over_tolerance:?}",
        reference.form, reference.path.display(), directory.parent().expect("package directory").display(),
        manifest.text_features, manifest.labels.len(), worst <= TOLERANCE, id_mismatches.len()
    );
    assert!(id_mismatches.is_empty(), "{id_mismatches:#?}");
}
