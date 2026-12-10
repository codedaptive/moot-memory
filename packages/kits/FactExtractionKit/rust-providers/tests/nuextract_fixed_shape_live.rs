//! Live check of the candle NuExtract engine at its export receipt's fixed
//! prefill shape. Ignored by default; an explicit run requires
//! `MOOTX01_TINY_GGUF` naming a GGUF with `tokenizer.json` and
//! `export-receipt.json` beside it. `MOOTX01_TINY_PROMPTS` optionally names
//! a JSON-lines file of `{"prompt": ...}` entries to run before the refusal.

use std::path::PathBuf;

use fact_extraction_kit::{FactExtractionError, FactExtractorKind, FactExtractorModelSpec};
use fact_extraction_kit_providers::candle_nuextract::CandleNuExtract;
use fact_extraction_kit_providers::{NuExtractArchitecture, NuExtractExportReceipt};

#[test]
#[ignore = "requires MOOTX01_TINY_GGUF (a GGUF with tokenizer.json and export-receipt.json beside it)"]
fn the_engine_runs_prompts_at_the_receipt_shape_and_refuses_a_longer_one() {
    let gguf = PathBuf::from(std::env::var("MOOTX01_TINY_GGUF").expect("MOOTX01_TINY_GGUF: GGUF path"));
    let tokenizer = gguf.with_file_name("tokenizer.json");
    let receipt = NuExtractExportReceipt::beside(&gguf).expect("export receipt beside the GGUF");
    let spec = FactExtractorModelSpec {
        provider_id: "live".into(),
        model_id: "numind/NuExtract-1.5-tiny".into(),
        model_version: "live".into(),
        schema_version: "kgfact-extraction-v1".into(),
        extractor_kind: FactExtractorKind::SpecializedModel,
        maximum_input_characters: 12_000,
        maximum_facts_per_source: 64,
    };
    let mut engine = CandleNuExtract::load(&gguf, &tokenizer, NuExtractArchitecture::Qwen2, 1024,
        receipt.prefill_tokens, spec, fact_extraction_kit::FactComputeUnit::Gpu,
        model_runtime_kit::ModelPlacements::shared())
        .expect("the 4-bit GGUF loads");
    if let Ok(prompts) = std::env::var("MOOTX01_TINY_PROMPTS") {
        let text = std::fs::read_to_string(prompts).expect("prompts file");
        for line in text.lines().filter(|line| !line.trim().is_empty()) {
            let value: serde_json::Value = serde_json::from_str(line).expect("prompt line");
            let prompt = value["prompt"].as_str().expect("prompt text");
            let output = engine.generate_raw(prompt, receipt.prefill_tokens, None);
            // One line per entry for the memory run's record. An entry may still be
            // refused (for example, no complete JSON object); that is the model's
            // answer, not a shape failure.
            println!("live-entry {}", serde_json::json!({"ok": output.is_ok(),
                "output": output.as_ref().ok(), "error": output.as_ref().err().map(|e| format!("{e:?}"))}));
            assert!(!matches!(&output, Err(FactExtractionError::NeedsSubdivision(reason))
                if reason == "prompt exceeds the fixed prefill shape"), "an entry under the shape was refused");
        }
    }
    // A prompt past the shape is refused before any forward pass.
    // Longer than the shape, and short enough to pass the context check before it.
    let long = "Maya Lopez works as a nurse in Lisbon. ".repeat(receipt.prefill_tokens / 6);
    match engine.generate_raw(&long, usize::MAX, None) {
        Err(FactExtractionError::NeedsSubdivision(reason)) =>
            assert_eq!(reason, "prompt exceeds the fixed prefill shape"),
        other => panic!("expected needs-subdivision, got {other:?}"),
    }
}
