//! Runtime failure and asset verification through the MootAI host's public API.
//! The child speaks the framed protocol without loading a model, so these tests
//! exercise host lifecycle and runtime policy independently of inference.

use super::NuExtractRuntimeBackendFactory;
use crate::NuExtractWorkerConfig;
use fact_extraction_kit::FactExtractionRequest;
use model_runtime_kit::mootai_child::MootAIChild;
use model_runtime_kit::{now_millis, ModelPackageDescriptor, ModelRuntimeBackend, RuntimeFailure, StructuredGenerationRequest};
use std::sync::atomic::AtomicBool;
use uuid::Uuid;
use model_runtime_kit::protocol::{write_frame, WorkerResponse};
use model_runtime_kit::ModelAsset;
use sha2::{Digest, Sha256};
use std::os::unix::fs::PermissionsExt;
use std::path::Path;

/// The engine's files and a child executable, with hashes fixed before launch.
struct Fixture {
    directory: tempfile::TempDir,
    child: MootAIChild,
    factory: NuExtractRuntimeBackendFactory,
    descriptor: ModelPackageDescriptor,
}

impl Fixture {
    fn new() -> Self {
        let directory = tempfile::tempdir().unwrap();
        let root = directory.path();
        let executable = root.join("mootai.sh");
        // Each fresh child consumes its request before answering. Request ids
        // continue across launches, so the script copies the id from the frame.
        let script = r#"#!/bin/sh
while :; do
  length=$(dd bs=1 count=4 2>/dev/null | od -An -tu1 | awk 'NF==4{print $1*16777216+$2*65536+$3*256+$4; exit}')
  [ -z "$length" ] && exit 0
  body=$(dd bs=1 count="$length" 2>/dev/null)
  printf '%s' "$body" > "$0.request"
  request=$(printf '%s' "$body" | sed -n 's/.*"requestId":\([0-9]*\).*/\1/p')
  reply=$(sed "s/\"requestId\":0/\"requestId\":$request/" "$0.response")
  size=$(printf '%s' "$reply" | wc -c | tr -d ' ')
  printf "\\$(printf '%03o' $((size/16777216%256)))\\$(printf '%03o' $((size/65536%256)))\\$(printf '%03o' $((size/256%256)))\\$(printf '%03o' $((size%256)))"
  printf '%s' "$reply"
done
"#;
        std::fs::write(&executable, script).unwrap();
        std::fs::set_permissions(&executable, std::fs::Permissions::from_mode(0o700)).unwrap();
        // Use the protocol serializer, rather than a second hand-written
        // envelope, to keep the fixture's response current with the wire API.
        let mut frame = Vec::new();
        write_frame(&mut frame, &WorkerResponse::raw_success(0, "{}".into())).unwrap();
        std::fs::write(root.join("mootai.sh.response"), &frame[4..]).unwrap();
        let gguf = root.join("model.gguf");
        let tokenizer = root.join("tokenizer.json");
        std::fs::write(&gguf, b"weights").unwrap();
        std::fs::write(&tokenizer, b"{}").unwrap();
        let assets = vec![asset("model.gguf", &gguf), asset("tokenizer.json", &tokenizer)];
        let installed_bytes = assets.iter().map(|asset| asset.bytes).sum();
        let mut descriptor = ModelPackageDescriptor { package_id: String::new(), checkpoint_revision: "test".into(),
            assets, tokenizer_hash: String::new(), architecture: "nuextract-candle-tiny".into(), precision: "gguf-q4_0".into(),
            backend_abi: "nuextract-worker-v3".into(), adapter_version: "test".into(),
            supported_task_kinds: ["structured-generation".into()].into(), languages: ["en".into()].into(),
            input_limit: 1024, output_limit: 64, installed_bytes, estimated_peak_bytes: installed_bytes };
        descriptor.package_id = descriptor.derived_package_id().unwrap();
        let config = NuExtractWorkerConfig::tiny_v1_5(&gguf, &tokenizer, "test", 1024);
        let child = MootAIChild::new(&executable, vec!["serve".into()], Default::default(), None).unwrap();
        Self { directory, child, factory: NuExtractRuntimeBackendFactory { config }, descriptor }
    }

    fn backend(&self) -> Box<dyn ModelRuntimeBackend> {
        self.factory.load_in(&self.child, &self.descriptor).unwrap()
    }
}

fn asset(name: &str, path: &Path) -> ModelAsset {
    let bytes = std::fs::read(path).unwrap();
    let sha256 = Sha256::digest(&bytes).iter().map(|byte| format!("{byte:02x}")).collect::<String>();
    ModelAsset::new(name, path.display().to_string(), sha256, i64::try_from(bytes.len()).unwrap())
}

fn request(body: serde_json::Value) -> StructuredGenerationRequest {
    StructuredGenerationRequest { request_id: Uuid::new_v4(), rendered_input: serde_json::to_vec(&body).unwrap(),
        maximum_output_tokens: 64, deadline_millis: now_millis() + 60_000 }
}

fn raw_request() -> StructuredGenerationRequest {
    request(serde_json::json!({"prompt": "p", "maximumInputTokens": 64, "maximumChunks": 1,
        "maximumFacts": 4, "deadlineUnixMilliseconds": null}))
}

/// Raw-template generation sends the child the prompt and every work-budget field unchanged.
/// Rust-only: checks runtime-factory forwarding; ModelRuntimeKit's Swift classifierFramesMatchTheGoldenJSON checks codec round-tripping instead.
#[test]
fn a_shaped_frame_carries_the_whole_budget_as_swift_does() {
    let fixture = Fixture::new();
    let mut backend = fixture.backend();
    let body = serde_json::json!({"prompt": "Extract facts about \"Ada\".\nReturn JSON.",
        "maximumInputTokens": 64, "maximumChunks": 3, "maximumFacts": 7,
        "deadlineUnixMilliseconds": 2_000_000_000_000_i64});
    backend.generate(&request(body.clone()), &AtomicBool::new(false)).unwrap();
    let captured = std::fs::read(fixture.directory.path().join("mootai.sh.request")).unwrap();
    let frame: serde_json::Value = serde_json::from_slice(&captured).unwrap();
    assert_eq!(frame["shapedPrompt"], body);
    assert_eq!(fixture.child.child_launches(), 1);
}

/// A missing engine file makes loading unavailable before the child can start.
/// Rust-only: load_in rejects missing assets synchronously; Swift checks them when constructing its Tiny extractor.
#[test]
fn missing_assets_fail_before_a_process_can_start() {
    for filename in ["model.gguf", "tokenizer.json"] {
        let fixture = Fixture::new();
        std::fs::remove_file(fixture.directory.path().join(filename)).unwrap();
        let result = fixture.factory.load_in(&fixture.child, &fixture.descriptor);
        assert_eq!(fixture.child.child_launches(), 0);
        assert!(matches!(result, Err(RuntimeFailure::UnavailableBackend)),
            "missing {filename} must be refused at load time");
    }
}

/// Construction succeeds while the executable exists; a later launch cannot.
/// Unlike unloading, which permits a new launch, this is an unavailable host.
#[test]
fn an_unavailable_mootai_host_is_unavailable_for_a_raw_template_request() {
    let fixture = Fixture::new();
    let mut backend = fixture.backend();
    std::fs::remove_file(fixture.directory.path().join("mootai.sh")).unwrap();
    assert_eq!(backend.generate(&raw_request(), &AtomicBool::new(false)).unwrap_err(), RuntimeFailure::UnavailableBackend);
    assert_eq!(fixture.child.child_launches(), 0);
}

/// Extraction and raw-template requests take different error-mapping branches.
#[test]
fn an_unavailable_mootai_host_is_unavailable_for_an_extraction_request() {
    let fixture = Fixture::new();
    let mut backend = fixture.backend();
    std::fs::remove_file(fixture.directory.path().join("mootai.sh")).unwrap();
    let extraction = FactExtractionRequest { source_id: "source".into(), source_digest: "digest".into(),
        source_text: "text".into(), eligible_source_spans: vec![], maximum_facts: 4 };
    let request = request(serde_json::to_value(extraction).unwrap());
    assert_eq!(backend.generate(&request, &AtomicBool::new(false)).unwrap_err(), RuntimeFailure::UnavailableBackend);
    assert_eq!(fixture.child.child_launches(), 0);
}

/// A running child keeps its loaded engine, but a new child reads the assets
/// afresh. Once a changed file is detected, restoring it cannot revive this
/// runtime backend: every later generation must remain refused.
#[test]
fn a_file_changed_before_a_new_mootai_launch_fails_that_generation_and_every_later_one() {
    let fixture = Fixture::new();
    let mut backend = fixture.backend();
    let cancelled = AtomicBool::new(false);
    backend.generate(&raw_request(), &cancelled).expect("the first child's files verify");
    assert_eq!(fixture.child.child_launches(), 1);
    std::fs::write(&fixture.factory.config.gguf_path, b"weighTs").unwrap();
    backend.generate(&raw_request(), &cancelled).expect("no new launch, no new check");
    assert_eq!(fixture.child.child_launches(), 1);
    backend.unload();
    assert!(!fixture.child.is_running());
    assert_eq!(backend.generate(&raw_request(), &cancelled).unwrap_err(), RuntimeFailure::AssetMismatch);
    assert_eq!(fixture.child.child_launches(), 2);
    assert!(!fixture.child.is_running());
    std::fs::write(&fixture.factory.config.gguf_path, b"weights").unwrap();
    for _ in 0..2 {
        assert_eq!(backend.generate(&raw_request(), &cancelled).unwrap_err(), RuntimeFailure::AssetMismatch);
    }
    assert_eq!(fixture.child.child_launches(), 2);
}
