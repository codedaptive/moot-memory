//! The artifact names, and the factories' refusals: a missing asset is `ModelUnavailable`, candle only explicitly.

use std::path::PathBuf;

use corpus_kit::encoder::{CrossEncoderProfile, EncoderError, EncoderRuntime};
use corpus_kit_providers::onnx_span_inference::{artifact_name_for, OnnxSpanInference};
use corpus_kit_providers::{PairScorerFactory, SpanEncoderFactory};

use super::support::*;

#[test]
fn artifact_names_follow_the_exports() {
    assert_eq!(artifact_name_for("arctic-embed-s-w60"), "ArcticEmbedS");
    assert_eq!(artifact_name_for("ms-marco-minilm-l6-cross-v1"), "MsMarcoMinilmL6CrossV1");
    assert_eq!(artifact_name_for("other-model"), "other-model");
    assert_eq!(OnnxSpanInference::artifact_name(&arctic_spec()), "ArcticEmbedS");
}

#[test]
fn a_directory_without_the_graphs_is_model_unavailable_on_the_onnx_runtime() {
    let dir = scratch("nographs");
    let vocab_path = dir.join("vocab.txt");
    // The real vocabulary's digest is the spec's, so the hash check passes
    // and the asset check is what refuses.
    let real = std::env::var_os("MOOT_ONNX_ENCODER_ASSETS").map(|root| PathBuf::from(root).join("arctic-embed-s-w60/vocab.txt"));
    match real.filter(|p| p.is_file()) {
        Some(real) => {
            std::fs::copy(real, &vocab_path).unwrap();
            let spec = arctic_spec();
            match SpanEncoderFactory::make_with_runtime(&spec, &dir, 64, 1, EncoderRuntime::Onnx) {
                Err(EncoderError::ModelUnavailable(reason)) => assert!(reason.contains("ArcticEmbedS"), "{reason}"),
                Err(other) => panic!("expected ModelUnavailable, got {other:?}"),
                Ok(_) => panic!("expected ModelUnavailable, got a loaded encoder"),
            }
            match PairScorerFactory::make_with_runtime(&CrossEncoderProfile::minilm_l6(), &dir, 8, EncoderRuntime::Onnx) {
                Err(EncoderError::ModelUnavailable(reason)) => assert!(reason.contains("MsMarcoMinilmL6CrossV1"), "{reason}"),
                Err(other) => panic!("expected ModelUnavailable, got {other:?}"),
                Ok(_) => panic!("expected ModelUnavailable, got a loaded scorer"),
            }
        }
        None => {
            // Without the real vocabulary the hash check refuses first, which
            // is still a refusal and never a candle load.
            write_small_vocab(&dir);
            assert!(matches!(
                SpanEncoderFactory::make_with_runtime(&arctic_spec(), &dir, 64, 1, EncoderRuntime::Onnx),
                Err(EncoderError::TokenizerMismatch { .. })
            ));
        }
    }
}

#[test]
fn candle_is_chosen_only_explicitly_and_a_build_without_it_says_so() {
    let dir = scratch("candle-explicit");
    write_small_vocab(&dir);
    let mut spec = arctic_spec();
    spec.tokenizer_hash = SpanEncoderFactory::hex_digest(&std::fs::read(dir.join("vocab.txt")).unwrap());
    let result = SpanEncoderFactory::make_with_runtime(&spec, &dir, 64, 1, EncoderRuntime::Candle);
    match result {
        // No HF triple in the directory: the candle runtime refuses it, or a
        // build without the feature refuses the runtime. Either way nothing
        // switched to ONNX.
        Err(EncoderError::ModelUnavailable(reason)) | Err(EncoderError::LoadFailed(reason)) => {
            // The scratch directory's own name (`onnx-encoder-tests-…`) is not a mention of the runtime.
            let without_path = reason.replace(&dir.display().to_string(), "<dir>");
            assert!(!without_path.contains("onnx"), "candle selected, onnx must not be mentioned: {reason}")
        }
        Err(other) => panic!("expected a refusal, got {other:?}"),
        Ok(_) => panic!("expected a refusal, got a loaded encoder"),
    }
}
