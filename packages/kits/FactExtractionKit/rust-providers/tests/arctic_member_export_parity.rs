//! Smoke test of a real exported Arctic finder member (`candle/`) against the
//! lab's reference scores (plan 3 A1 round trip). Ignored by default; run with
//! `MOOT_ARCTIC_FINDER_MEMBER` naming the member directory (an Arctic member
//! subdirectory of an exported `kgf-finders-v2` package, the export's
//! `candle/`) and `--ignored`. `reference.json` (`labels`, `temperature`,
//! `length` 512, and `spans` with `input_ids` and `probabilities`) is read from
//! the member directory. The Swift twin is
//! `Tests/FactExtractionKitTests/ArcticMemberExportParityTests.swift` on
//! `coreai/`; the GLiClass twin of this test is
//! `gliclass_selector_export_parity.rs`.
//!
//! The member loads through the product path, `CandleArcticSelector::load_member`,
//! and is scored as AriaMcpKit's Arctic member runtime scores it: its
//! `categories` head over the span text. The product's WordPiece ids for every
//! span must equal the lab's `input_ids`, and every label's probability must be
//! within 0.01 of the reference.

use fact_extraction_kit_providers::{ArcticMemberManifest, CandleArcticSelector};
use fact_extraction_kit_providers::arctic_selector::graph_length;
use serde::Deserialize;
use std::path::PathBuf;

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

#[test]
#[ignore = "requires MOOT_ARCTIC_FINDER_MEMBER naming an Arctic member of an exported candle finder package"]
fn exported_arctic_finder_member_forward_parity() {
    let directory = PathBuf::from(std::env::var("MOOT_ARCTIC_FINDER_MEMBER").expect("member directory"));
    let reference: Reference =
        serde_json::from_slice(&std::fs::read(directory.join("reference.json")).expect("reference.json")).expect("reference shape");
    let manifest = ArcticMemberManifest::load(&directory).expect("valid member manifest");
    assert_eq!(reference.labels, manifest.labels());
    assert_eq!(reference.temperature, manifest.temperature);
    assert_eq!(reference.length, 512);
    assert_eq!(manifest.sequence_lengths(), &[512]);
    let selector = CandleArcticSelector::load_member(&directory).expect("member loads");

    let (mut worst, mut worst_span, mut worst_label) = (0.0f64, String::new(), String::new());
    let (mut id_mismatches, mut over_tolerance) = (Vec::new(), Vec::new());
    for span in &reference.spans {
        let name = format!("{}#{}", span.row_id, span.span_index);
        let ids = selector.input_ids(&span.text).unwrap();
        if ids != span.input_ids {
            let first = ids.iter().zip(&span.input_ids).position(|(a, b)| a != b).unwrap_or(ids.len().min(span.input_ids.len()));
            id_mismatches.push(format!("{name}: product {} ids, lab {}, first difference at {first}", ids.len(), span.input_ids.len()));
        }
        let scores = selector.score_heads(&span.text).expect("span scores").remove("categories").expect("categories head");
        let (mut span_worst, mut span_label) = (0.0f64, String::new());
        for (label, expected) in reference.labels.iter().zip(&span.probabilities) {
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
    }
    selector.unload().unwrap();
    println!(
        "arctic-parity candle spans={} labels={} max_abs_diff={worst} worst_span={worst_span} worst_label={worst_label} id_mismatches={} over_tolerance={}",
        reference.spans.len(), reference.labels.len(), id_mismatches.len(), over_tolerance.len()
    );
    assert!(id_mismatches.is_empty(), "{id_mismatches:#?}");
    assert!(over_tolerance.is_empty(), "{over_tolerance:#?}");
}

/// Swift twin: `exportedArcticFinderMemberBoundarySpans`.
// slow: runs the shipped encoder on the shortest and longest reference spans.
#[test]
#[ignore = "requires MOOT_ARCTIC_FINDER_MEMBER naming an Arctic member of an exported candle finder package"]
fn exported_arctic_finder_member_boundary_spans() {
    let directory = PathBuf::from(std::env::var("MOOT_ARCTIC_FINDER_MEMBER").expect("member directory"));
    let reference: Reference = serde_json::from_slice(&std::fs::read(directory.join("reference.json")).expect("reference.json"))
        .expect("reference shape");
    let manifest = ArcticMemberManifest::load(&directory).expect("valid member manifest");
    assert_eq!(reference.length, 512);
    assert_eq!(reference.labels, manifest.labels());
    assert_eq!(manifest.sequence_lengths(), &[512]);
    let selector = CandleArcticSelector::load_member(&directory).expect("member loads");
    // Retokenize with the product's unpadded tokenizer; the reference ids may be padded.
    let spans: Vec<_> = reference.spans.iter().map(|span| (span, selector.input_ids(&span.text).unwrap().len())).collect();
    let shortest = spans.iter().min_by_key(|(_, count)| count).expect("missing shortest reference span");
    let longest = spans.iter().max_by_key(|(_, count)| count).expect("missing longest reference span");
    assert_eq!(longest.1, 512, "longest reference span must have 510 content tokens");
    for (boundary, (span, total_tokens)) in [("shortest", shortest), ("longest", longest)] {
        let name = format!("{}#{} ({boundary}, {} content tokens)", span.row_id, span.span_index, total_tokens - 2);
        assert_eq!(graph_length(*total_tokens, manifest.sequence_lengths()), Some(512), "{name}");
        assert_eq!(span.probabilities.len(), reference.labels.len(), "{name}: probability count");
        let scores = selector.score_heads(&span.text).expect("boundary span scores").remove("categories").expect("categories head");
        for (label, expected) in reference.labels.iter().zip(&span.probabilities) {
            let observed = scores[label];
            assert!((observed - expected).abs() <= TOLERANCE, "{name}/{label}: product {observed}, lab {expected}");
        }
        use std::io::Write;
        writeln!(std::io::stdout(), "arctic-boundary scored {name}").unwrap();
    }
    selector.unload().unwrap();
}
