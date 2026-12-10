//! The two Bonsai judges against the shared vectors
//! `Tests/Conformance/fact_judge_models_v1.json` (the lab's
//! `export_bonsai_judges.py reference`: per judge, 20 cases with the span, the
//! claim as that judge renders it, the exact Qwen3 token ids and the lab's
//! P(true) from the canonical fp32 model), and the Bonsai package rules.
//!
//! Always run: each judge's rendering of every case and its token ids, through
//! the vendored Bonsai tokenizer (`bonsai_tokenizer_v1.json`, the export's
//! `tokenizer.json` byte for byte), must equal the lab's exactly. The package
//! rules are in `fact_judge_package_rules.rs`, which runs without `candle`.
//!
//! Ignored by default, run with `--ignored` and the env var set (one model is
//! resident at a time; run them with `--test-threads=1`):
//! - `MOOT_BONSAI_HEADS_JUDGE` names an exported candle `bonsai-heads-v1`
//!   package, `MOOT_BONSAI_LORA_JUDGE` a candle `bonsai-lora-v1` package: the
//!   package loads through `FactJudgePackage` and every case's P(true) must be
//!   within 0.01 of the lab's;
//! - `MOOT_BONSAI_LORA_NONZERO` names a directory with a non-zero
//!   `adapter.safetensors` and the lab's `reference.json` for it (the stand-in
//!   adapter has B = 0, so it cannot show the adapter is applied): with the
//!   base and tokenizer of the `MOOT_BONSAI_LORA_JUDGE` package, every row is
//!   within 0.01 of the lab and at least one row moves more than 0.01 from the
//!   zero adapter's score.
//!
//! The Swift twin is `Tests/FactExtractionKitTests/BonsaiJudgeConformanceTests.swift`
//! on the `coreai` packages.

use fact_extraction_kit::{FactJudge, FactJudgeCandidate};
use fact_extraction_kit_providers::bonsai_judge::{bonsai_answer_ids, bonsai_heads_ids, bonsai_lora_ids, CandleBonsaiLoRAJudge};
use fact_extraction_kit_providers::bonsai_judge_text::{heads_claim, lora_claim};
use fact_extraction_kit_providers::FactJudgePackage;
use serde::Deserialize;
use serde_json::Value;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use tokenizers::Tokenizer;

/// The plan's round-trip bound (A1, the lab's `export_bonsai_judges.BAR`): the
/// reference is the canonical fp32 PyTorch model, so a port is held to 0.01 on
/// P(true), not to bit equality.
const TOLERANCE: f64 = 0.01;

#[derive(Deserialize)]
struct Vectors {
    judges: Judges,
}
#[derive(Deserialize)]
struct Judges {
    #[serde(rename = "bonsai-heads-v1")]
    heads: HeadsJudge,
    #[serde(rename = "bonsai-lora-v1")]
    lora: LoraJudge,
}
#[derive(Deserialize)]
struct HeadsJudge {
    cases: Vec<HeadsCase>,
    /// Synthetic rows the validation cases do not reach: an empty field, control characters, a text over the limit.
    extra_cases: Vec<HeadsCase>,
}
#[derive(Deserialize)]
struct HeadsCase {
    row_id: String,
    text: String,
    claim: String,
    state_ids: Vec<u32>,
    true_ids: Vec<u32>,
    false_ids: Vec<u32>,
    p_true: f64,
    #[serde(default)]
    over_limit: bool,
}
#[derive(Deserialize)]
struct LoraJudge {
    yes_ids: Vec<u32>,
    no_ids: Vec<u32>,
    cases: Vec<LoraCase>,
    extra_cases: Vec<LoraCase>,
}
#[derive(Deserialize)]
struct LoraCase {
    row_id: String,
    text: String,
    claim: String,
    prompt_ids: Vec<u32>,
    p_true: f64,
    #[serde(default)]
    over_limit: bool,
}

fn conformance() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../Tests/Conformance")
}

fn vectors() -> Vectors {
    serde_json::from_slice(&std::fs::read(conformance().join("fact_judge_models_v1.json")).unwrap()).unwrap()
}

fn tokenizer() -> Tokenizer {
    Tokenizer::from_file(conformance().join("bonsai_tokenizer_v1.json")).unwrap()
}

/// The candidate behind a case: the LoRA claim is the lab's
/// `{"fields", "template"}` JSON, so it carries the template and fields both
/// judges render from (the heads claim has spaced the template's `_`).
fn candidate(lora_claim_json: &str) -> FactJudgeCandidate {
    #[derive(Deserialize)]
    struct Claim {
        template: String,
        fields: BTreeMap<String, String>,
    }
    let claim: Claim = serde_json::from_str(lora_claim_json).unwrap();
    FactJudgeCandidate { template: claim.template, variant: None, fields: claim.fields }
}

#[test]
fn every_case_renders_and_tokenizes_as_the_lab_for_both_judges() {
    // slow: parses the real 11.4 MB vendored Bonsai tokenizer and encodes every lab case with it; the point is that the vendored tokenizer reproduces the lab's token ids.
    let vectors = vectors();
    let tokenizer = tokenizer();
    assert_eq!(vectors.judges.heads.cases.len(), 20);
    assert_eq!(vectors.judges.lora.cases.len(), 20);
    for (heads, lora) in vectors.judges.heads.cases.iter().zip(&vectors.judges.lora.cases) {
        assert_eq!(heads.row_id, lora.row_id);
        assert_eq!(heads.text, lora.text);
        let c = candidate(&lora.claim);
        assert_eq!(lora_claim(&c), lora.claim, "{}", lora.row_id);
        assert_eq!(heads_claim(&c), heads.claim, "{}", heads.row_id);
        let [state, yes, no] = bonsai_heads_ids(&tokenizer, &c, &heads.text).unwrap();
        assert_eq!(state, heads.state_ids, "{} state", heads.row_id);
        assert_eq!(yes, heads.true_ids, "{} true", heads.row_id);
        assert_eq!(no, heads.false_ids, "{} false", heads.row_id);
        assert_eq!(bonsai_lora_ids(&tokenizer, &c, &lora.text).unwrap(), lora.prompt_ids, "{} prompt", lora.row_id);
    }
    // The extra rows: an empty field (heads drops it, LoRA keeps it), control characters, a text over the limit.
    assert_eq!(vectors.judges.heads.extra_cases.len(), 3);
    for (heads, lora) in vectors.judges.heads.extra_cases.iter().zip(&vectors.judges.lora.extra_cases) {
        let c = candidate(&lora.claim);
        assert_eq!(lora_claim(&c), lora.claim, "{}", lora.row_id);
        assert_eq!(heads_claim(&c), heads.claim, "{}", heads.row_id);
        let [state, yes, no] = bonsai_heads_ids(&tokenizer, &c, &heads.text).unwrap();
        assert_eq!((state, yes, no), (heads.state_ids.clone(), heads.true_ids.clone(), heads.false_ids.clone()), "{}", heads.row_id);
        assert_eq!(bonsai_lora_ids(&tokenizer, &c, &lora.text).unwrap(), lora.prompt_ids, "{} prompt", lora.row_id);
    }
    assert!(vectors.judges.heads.extra_cases.iter().any(|c| c.over_limit));
    assert!(vectors.judges.lora.extra_cases.iter().any(|c| c.over_limit));
    let (yes, no) = bonsai_answer_ids(&tokenizer).unwrap();
    assert_eq!(yes, vectors.judges.lora.yes_ids);
    assert_eq!(no, vectors.judges.lora.no_ids);
}

/// The lab's template digest from a package's manifest, so the gated tests do
/// not depend on which selector library the stand-ins were packaged against.
fn manifest_digest(package: &Path) -> String {
    let manifest: Value = serde_json::from_slice(&std::fs::read(package.join("judge_manifest.json")).unwrap()).unwrap();
    manifest["template_sha256"].as_str().unwrap().to_owned()
}

fn package_judge(env: &str) -> (PathBuf, FactJudgePackage) {
    let directory = PathBuf::from(std::env::var(env).unwrap_or_else(|_| panic!("{env} names a package")));
    let package = FactJudgePackage::load(&directory, &manifest_digest(&directory)).expect("the package loads");
    (directory, package)
}

/// Scores every case and reports the worst difference; returns the over-tolerance cases.
fn score(judge: &dyn FactJudge, label: &str, cases: Vec<(String, FactJudgeCandidate, String, f64)>) -> (f64, Vec<String>, Vec<f64>) {
    let (mut worst, mut over, mut scores) = (0f64, Vec::new(), Vec::new());
    for (row, candidate, text, expected) in cases {
        let observed = match judge.judge(&candidate, &text, &fact_extraction_kit::FactSourceAccess::LOCAL_ONLY).expect("the case scores") {
            fact_extraction_kit::FactJudgment::Local { confidence } => confidence,
            other => panic!("an on-device judge answered {other:?}"),
        };
        let difference = (observed - expected).abs();
        println!("bonsai-parity candle {label} row={row} product={observed} lab={expected} abs_diff={difference}");
        worst = worst.max(difference);
        if difference > TOLERANCE {
            over.push(format!("{row}: product {observed}, lab {expected}"));
        }
        scores.push(observed);
    }
    println!("bonsai-parity candle {label} max_abs_diff={worst} over_tolerance={}", over.len());
    (worst, over, scores)
}

/// The package's `max_tokens` from its manifest.
fn max_tokens(package: &Path) -> usize {
    let manifest: Value = serde_json::from_slice(&std::fs::read(package.join("judge_manifest.json")).unwrap()).unwrap();
    manifest["max_tokens"].as_u64().unwrap() as usize
}

/// Every over-limit row is refused, before any model run, with the reason both ports give
/// (`length_refusal`): the first text over the package's `max_tokens` and its length.
fn refuses_over_limit(judge: &dyn FactJudge, package: &Path, rows: Vec<(FactJudgeCandidate, String, usize)>) {
    let limit = max_tokens(package);
    assert!(!rows.is_empty());
    for (candidate, text, tokens) in rows {
        let reason = format!("bonsai judge: text is {tokens} tokens, over the package's max_tokens {limit}");
        match judge.judge(&candidate, &text, &fact_extraction_kit::FactSourceAccess::LOCAL_ONLY) {
            Err(fact_extraction_kit::FactExtractionError::InferenceFailed(r)) => assert_eq!(r, reason),
            other => panic!("expected the length refusal, got {other:?}"),
        }
        println!("bonsai-parity candle refused over-limit text tokens={tokens} max_tokens={limit}");
    }
}

#[test]
#[ignore = "requires MOOT_BONSAI_HEADS_JUDGE naming an exported candle bonsai-heads-v1 package"]
fn exported_bonsai_heads_package_scores_as_the_lab() {
    let (directory, package) = package_judge("MOOT_BONSAI_HEADS_JUDGE");
    assert_eq!(package.architecture, "bonsai-heads-v1");
    assert_eq!(package.runtime.as_deref(), Some("candle"));
    let vectors = vectors();
    let fits = |c: &&HeadsCase| !c.over_limit;
    let rows = vectors.judges.heads.cases.iter().chain(vectors.judges.heads.extra_cases.iter().filter(fits));
    let claims = vectors.judges.lora.cases.iter().chain(vectors.judges.lora.extra_cases.iter().filter(|c| !c.over_limit));
    let cases = rows.zip(claims).map(|(h, l)| (h.row_id.clone(), candidate(&l.claim), h.text.clone(), h.p_true)).collect();
    let (_, over, _) = score(package.judge.as_ref(), "bonsai-heads-v1", cases);
    assert!(over.is_empty(), "{over:#?}");
    refuses_over_limit(package.judge.as_ref(), &directory, vectors.judges.heads.extra_cases.iter().zip(&vectors.judges.lora.extra_cases)
        .filter(|(h, _)| h.over_limit).map(|(h, l)| (candidate(&l.claim), h.text.clone(), h.state_ids.len())).collect());
}

/// The run `exported_bonsai_heads_package_scores_as_the_lab` makes, over the same shared vectors and through
/// the product judge, without the parity check: for a trained package, whose scores are its own and not those of
/// the lab stand-in the vectors carry. The reference generator, `shared/coreai/export_bonsai_judges.py receipt --measure-only`,
/// measures
/// the package's receipt from this run. Swift twin: `exportedHeadsPackageMeasure`.
#[test]
#[ignore = "requires MOOT_BONSAI_HEADS_JUDGE_MEASURE naming an exported candle bonsai-heads-v1 package"]
fn exported_bonsai_heads_package_scores_for_its_receipt() {
    let (directory, package) = package_judge("MOOT_BONSAI_HEADS_JUDGE_MEASURE");
    assert_eq!(package.architecture, "bonsai-heads-v1");
    assert_eq!(package.runtime.as_deref(), Some("candle"));
    let vectors = vectors();
    let fits = |c: &&HeadsCase| !c.over_limit;
    let rows = vectors.judges.heads.cases.iter().chain(vectors.judges.heads.extra_cases.iter().filter(fits));
    let claims = vectors.judges.lora.cases.iter().chain(vectors.judges.lora.extra_cases.iter().filter(|c| !c.over_limit));
    let cases = rows.zip(claims).map(|(h, l)| (h.row_id.clone(), candidate(&l.claim), h.text.clone(), h.p_true)).collect();
    let (_, _, scores) = score(package.judge.as_ref(), "bonsai-heads-v1", cases);
    assert!(!scores.is_empty() && scores.iter().all(|s| s.is_finite() && (0.0..=1.0).contains(s)), "{scores:?}");
    eprintln!("bonsai-measure candle bonsai-heads-v1 scored={}", scores.len());
    refuses_over_limit(package.judge.as_ref(), &directory, vectors.judges.heads.extra_cases.iter().zip(&vectors.judges.lora.extra_cases)
        .filter(|(h, _)| h.over_limit).map(|(h, l)| (candidate(&l.claim), h.text.clone(), h.state_ids.len())).collect());
}

#[test]
#[ignore = "requires MOOT_BONSAI_LORA_JUDGE naming an exported candle bonsai-lora-v1 package"]
fn exported_bonsai_lora_package_scores_as_the_lab() {
    let (directory, package) = package_judge("MOOT_BONSAI_LORA_JUDGE");
    assert_eq!(package.architecture, "bonsai-lora-v1");
    assert_eq!(package.runtime.as_deref(), Some("candle"));
    let lora = vectors().judges.lora;
    let (fits, over_limit): (Vec<LoraCase>, Vec<LoraCase>) = lora.cases.into_iter().chain(lora.extra_cases).partition(|c| !c.over_limit);
    let cases = fits.into_iter().map(|c| (c.row_id, candidate(&c.claim), c.text, c.p_true)).collect();
    let (_, over, _) = score(package.judge.as_ref(), "bonsai-lora-v1", cases);
    assert!(over.is_empty(), "{over:#?}");
    refuses_over_limit(package.judge.as_ref(), &directory,
        over_limit.into_iter().map(|c| (candidate(&c.claim), c.text, c.prompt_ids.len())).collect());
}

#[test]
#[ignore = "requires MOOT_BONSAI_LORA_JUDGE (a candle bonsai-lora-v1 package) and MOOT_BONSAI_LORA_NONZERO (a non-zero adapter and its lab reference)"]
fn a_non_zero_adapter_is_applied_and_scores_as_the_lab() {
    #[derive(Deserialize)]
    struct Reference {
        rows: Vec<LoraCase>,
    }
    let nonzero = PathBuf::from(std::env::var("MOOT_BONSAI_LORA_NONZERO").expect("MOOT_BONSAI_LORA_NONZERO names the fixture"));
    let reference: Reference = serde_json::from_slice(&std::fs::read(nonzero.join("reference.json")).unwrap()).unwrap();
    let rows = || reference.rows.iter().map(|r| (r.row_id.clone(), candidate(&r.claim), r.text.clone(), r.p_true)).collect();
    // The zero adapter first, then dropped, so one model is resident at a time.
    let (directory, package) = package_judge("MOOT_BONSAI_LORA_JUDGE");
    let (_, _, zero) = score(package.judge.as_ref(), "bonsai-lora-v1 zero-adapter", rows());
    drop(package);
    let manifest: Value = serde_json::from_slice(&std::fs::read(directory.join("judge_manifest.json")).unwrap()).unwrap();
    let file = |role: &str| directory.join(manifest["files"][role].as_str().unwrap());
    let judge = CandleBonsaiLoRAJudge::load(&file("base"), &file("tokenizer"), &nonzero.join("adapter.safetensors"), max_tokens(&directory))
        .expect("loads");
    let tokenizer = tokenizer();
    for row in &reference.rows {
        assert_eq!(bonsai_lora_ids(&tokenizer, &candidate(&row.claim), &row.text).unwrap(), row.prompt_ids, "{}", row.row_id);
    }
    let (_, over, applied) = score(&judge, "bonsai-lora-v1 nonzero-adapter", rows());
    assert!(over.is_empty(), "{over:#?}");
    let moved = zero.iter().zip(&applied).map(|(a, b)| (a - b).abs()).fold(0f64, f64::max);
    println!("bonsai-parity candle nonzero-adapter max_move_from_zero_adapter={moved}");
    assert!(moved > TOLERANCE, "the adapter moved no score by more than {TOLERANCE}: {moved}");
}
