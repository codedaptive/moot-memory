//! Parity of the ONNX Runtime seams against the candle providers on the
//! shared fixture (RUST_ONNX_ENCODER_SPEC Part 6): span vectors at cosine
//! at least 0.9997 and pair logits in the same order. Both runtimes load
//! from the same model directory, which holds the Hugging Face triple for
//! candle and the artifact's graph directory for ONNX:
//!
//! `MOOT_ONNX_ENCODER_ASSETS=<dir>` (as `onnx_encoder_tests`), with
//! `config.json`, `tokenizer.json` and `model.safetensors` beside the
//! graphs, and `ORT_DYLIB_PATH`. The test is ignored by default and asserts
//! these prerequisites when explicitly requested.

#![cfg(all(feature = "onnx", feature = "candle"))]

use std::path::PathBuf;

use corpus_kit::encoder::{CrossEncoderProfile, EncoderModelSpec, EncoderRuntime, Pooling};
use corpus_kit_providers::{EncoderModelSeed, PairScorerFactory, SpanEncoderFactory};

const FIXTURE: [&str; 6] = [
    "what is the capital of france",
    "the api timeout is 30 seconds",
    "paris is the capital and largest city of france",
    "grocery list apples and oranges and a long tail of words to make this row the longest of the three",
    "Amara just remembered Amara need to pick up groceries later",
    "the quarterly report is due on friday and the numbers are not in yet",
];

fn spec() -> EncoderModelSpec {
    EncoderModelSpec {
        model_id: EncoderModelSeed::MODEL_ID.to_string(),
        model_version: EncoderModelSeed::MODEL_VERSION.to_string(),
        dim: EncoderModelSeed::DIM,
        query_prefix: EncoderModelSeed::QUERY_PREFIX.to_string(),
        doc_prefix: EncoderModelSeed::DOC_PREFIX.to_string(),
        pooling: Pooling::Cls,
        tokenizer_hash: EncoderModelSeed::TOKENIZER_HASH.to_string(),
        window_words: EncoderModelSeed::WINDOW_WORDS,
        overlap_divisor: EncoderModelSeed::OVERLAP_DIVISOR,
        max_spans: EncoderModelSeed::MAX_SPANS,
        max_sequence: EncoderModelSeed::MAX_SEQUENCE,
    }
}

fn assets() -> Option<PathBuf> {
    std::env::var_os("ORT_DYLIB_PATH")?;
    std::env::var_os("MOOT_ONNX_ENCODER_ASSETS").map(PathBuf::from)
}

#[test]
#[ignore = "requires MOOT_ONNX_ENCODER_ASSETS, ORT_DYLIB_PATH and Arctic/MiniLM Hugging Face triples"]
fn span_vectors_agree_at_the_export_bar_and_pair_logits_keep_their_order() {
    let root = assets().expect("MOOT_ONNX_ENCODER_ASSETS and ORT_DYLIB_PATH are required");
    let arctic = root.join("arctic-embed-s-w60");
    assert!(
        arctic.join("model.safetensors").is_file(),
        "{} must contain the Hugging Face triple for candle",
        arctic.display()
    );
    let onnx = SpanEncoderFactory::make_with_runtime(&spec(), &arctic, 64, 1, EncoderRuntime::Onnx).expect("onnx span encoder");
    let candle = SpanEncoderFactory::make_with_runtime(&spec(), &arctic, 64, 1, EncoderRuntime::Candle).expect("candle span encoder");
    let a = onnx.encode_spans(&FIXTURE).unwrap();
    let b = candle.encode_spans(&FIXTURE).unwrap();
    let mut worst = 1.0f32;
    for (x, y) in a.iter().zip(&b) {
        let dot: f32 = x.iter().zip(y).map(|(p, q)| p * q).sum();
        worst = worst.min(dot); // both unit vectors
    }
    assert!(worst >= 0.9997, "span cosine against candle {worst}");
    let q_onnx = onnx.encode_query(FIXTURE[0]).unwrap();
    let q_candle = candle.encode_query(FIXTURE[0]).unwrap();
    let q: f32 = q_onnx.iter().zip(&q_candle).map(|(p, q)| p * q).sum();
    assert!(q >= 0.9997, "query cosine against candle {q}");

    let minilm = root.join("ms-marco-minilm-l6-cross-v1");
    assert!(
        minilm.join("model.safetensors").is_file(),
        "{} must contain the Hugging Face triple for candle",
        minilm.display()
    );
    let profile = CrossEncoderProfile::minilm_l6();
    let onnx = PairScorerFactory::make_with_runtime(&profile, &minilm, 8, EncoderRuntime::Onnx).expect("onnx pair scorer");
    let candle = PairScorerFactory::make_with_runtime(&profile, &minilm, 8, EncoderRuntime::Candle).expect("candle pair scorer");
    let spans = &FIXTURE[1..];
    let x = onnx.score(FIXTURE[0], spans).unwrap();
    let y = candle.score(FIXTURE[0], spans).unwrap();
    let order = |v: &[f32]| {
        let mut idx: Vec<usize> = (0..v.len()).collect();
        idx.sort_by(|&i, &j| v[j].partial_cmp(&v[i]).unwrap());
        idx
    };
    assert_eq!(order(&x), order(&y), "onnx {x:?} vs candle {y:?}");
}
