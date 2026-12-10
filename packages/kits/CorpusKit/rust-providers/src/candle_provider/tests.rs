use super::inner::*;
use synapsekit::EmbeddingProvider;
use engram_lib::Engram;

// The environment names the model directory; there is no default location, so
// every weight-requiring test skips when MOOT_CANDLE_MODEL_DIR is unset. Callers
// reach `model_dir()` only after `weights_present()` returned true.
fn model_dir() -> std::path::PathBuf {
    std::path::PathBuf::from(
        std::env::var_os("MOOT_CANDLE_MODEL_DIR")
            .expect("MOOT_CANDLE_MODEL_DIR must name the model directory"),
    )
}

/// Guard: returns true when MOOT_CANDLE_MODEL_DIR names a directory whose
/// model assets are present. All weight-requiring tests call this and skip when false.
fn weights_present() -> bool {
    std::env::var_os("MOOT_CANDLE_MODEL_DIR").is_some()
        && CandleNLProvider::assets_present(&model_dir())
}

// ── Weight-free tests ─────────────────────────────────────────────────

/// `assets_present` returns false when a non-existent path is given.
/// This exercises the graceful absent-asset detection path without
/// needing actual weights.
#[test]
fn assets_present_returns_false_for_nonexistent_dir() {
    let absent = std::path::Path::new("/tmp/candle-nl-provider-absent-dir-test");
    assert!(!CandleNLProvider::assets_present(absent));
}

/// `load` returns Err (not panic) when weights are absent.
#[test]
fn load_returns_err_when_assets_absent() {
    let absent = std::path::Path::new("/tmp/candle-nl-provider-absent-dir-test");
    let result = CandleNLProvider::load(absent);
    assert!(result.is_err(), "load must return Err when assets are absent");
}

/// Constants have expected values (projection seed is distinct from
/// existing MiniLM seed 0x4D49_4E4C_4D5F_7631).
#[test]
fn constants_are_expected() {
    assert_eq!(DIMENSION, 384);
    assert_eq!(MODEL_ID, "candle-minilm-l6-v2");
    // Projection seed must differ from all existing seeds (any collision
    // would mean two providers project to the same engram for identical
    // float input, breaking cross-provider distance guarantees).
    const MINILM_SEAM_SEED: u64 = 0x4D49_4E4C_4D5F_7631;
    const MPNET_SEAM_SEED: u64 = 0x4D50_4E45_545F_7631;
    const GEMMA_SEAM_SEED: u64 = 0x454D_4247_4D5F_7631;
    assert_ne!(CANDLE_NL_PROJECTION_SEED, MINILM_SEAM_SEED);
    assert_ne!(CANDLE_NL_PROJECTION_SEED, MPNET_SEAM_SEED);
    assert_ne!(CANDLE_NL_PROJECTION_SEED, GEMMA_SEAM_SEED);
}

// ── Weight-requiring tests (run with --include-ignored) ───────────────

/// §4.1 determinism: same input → byte-identical engrams on every call.
#[test]
#[ignore = "requires model weights: set MOOT_CANDLE_MODEL_DIR to a directory holding them"]
fn determinism_same_input_identical_engrams() {
    if !weights_present() {
        eprintln!("SKIP: model weights absent");
        return;
    }
    let p = CandleNLProvider::load(&model_dir()).unwrap();
    let text = "The estate coordinator provisions embedding providers at open time.";
    let a = p.embed(text).unwrap();
    let b = p.embed(text).unwrap();
    assert_eq!(a, b, "same input must produce bit-identical engrams");
}

/// Distinct inputs produce distinct engrams (sanity: provider is not
/// collapsing all inputs to a constant).
#[test]
#[ignore = "requires model weights: set MOOT_CANDLE_MODEL_DIR to a directory holding them"]
fn distinct_inputs_produce_distinct_engrams() {
    if !weights_present() {
        eprintln!("SKIP: model weights absent");
        return;
    }
    let p = CandleNLProvider::load(&model_dir()).unwrap();
    let a = p.embed("cats are small domestic mammals").unwrap();
    let b = p.embed("the stock market rose sharply today").unwrap();
    assert_ne!(a, b, "semantically unrelated inputs should rarely collide");
}

/// Empty input must return Engram::ZERO without touching inference.
#[test]
#[ignore = "requires model weights: set MOOT_CANDLE_MODEL_DIR to a directory holding them"]
fn empty_input_returns_zero_engram() {
    if !weights_present() {
        eprintln!("SKIP: model weights absent");
        return;
    }
    let p = CandleNLProvider::load(&model_dir()).unwrap();
    assert_eq!(p.embed("").unwrap(), Engram::ZERO);
    assert!(p.embed_float("").unwrap().is_empty());
    let (e, f) = p.embed_pair("").unwrap();
    assert_eq!(e, Engram::ZERO);
    assert!(f.is_empty());
}

/// embed_float dimension pin.
#[test]
#[ignore = "requires model weights: set MOOT_CANDLE_MODEL_DIR to a directory holding them"]
fn embed_float_returns_384_dim_vector() {
    if !weights_present() {
        eprintln!("SKIP: model weights absent");
        return;
    }
    let p = CandleNLProvider::load(&model_dir()).unwrap();
    let v = p.embed_float("dimension pin").unwrap();
    assert_eq!(v.len(), 384);
}

/// embed_pair is consistent with embed + embed_float (same pass, same result).
#[test]
#[ignore = "requires model weights: set MOOT_CANDLE_MODEL_DIR to a directory holding them"]
fn embed_pair_matches_embed_and_embed_float() {
    if !weights_present() {
        eprintln!("SKIP: model weights absent");
        return;
    }
    let p = CandleNLProvider::load(&model_dir()).unwrap();
    let text = "embed pair consistency check";
    let (pair_e, pair_f) = p.embed_pair(text).unwrap();
    let solo_e = p.embed(text).unwrap();
    let solo_f = p.embed_float(text).unwrap();
    assert_eq!(pair_e, solo_e, "embed_pair engram must match embed");
    assert_eq!(pair_f, solo_f, "embed_pair float must match embed_float");
}

/// embed_batch: empty-text slots must return Engram::ZERO; non-empty
/// slots must match individual embed calls.
#[test]
#[ignore = "requires model weights: set MOOT_CANDLE_MODEL_DIR to a directory holding them"]
fn embed_batch_handles_mixed_empty_and_nonempty() {
    if !weights_present() {
        eprintln!("SKIP: model weights absent");
        return;
    }
    let p = CandleNLProvider::load(&model_dir()).unwrap();
    let texts = ["hello world", "", "batch test"];
    let batch = p.embed_batch(&texts).unwrap();
    assert_eq!(batch.len(), 3);
    assert_eq!(batch[1], Engram::ZERO, "empty text at index 1 must be ZERO");
    // Non-empty results must match individual embeds (determinism).
    assert_eq!(batch[0], p.embed("hello world").unwrap());
    assert_eq!(batch[2], p.embed("batch test").unwrap());
}

/// Golden pin — first four raw (unnormalized) float components of a
/// known input, generated with model rev
/// 1110a243fdf4706b3f48f1d95db1a4f5529b4d41 (Candle 0.9.2, CPU path).
/// Catches silent weights/tokenizer/pooling drift. Asserted to 1e-5.
///
/// The values depend on the model, the tokenizer override and the pooling logic.
#[test]
#[ignore = "requires model weights: set MOOT_CANDLE_MODEL_DIR to a directory holding them"]
fn golden_pin_first_four_float_components() {
    if !weights_present() {
        eprintln!("SKIP: model weights absent");
        return;
    }
    let p = CandleNLProvider::load(&model_dir()).unwrap();
    let v = p.embed_float("the quick brown fox jumps over the lazy dog").unwrap();
    // GOLDEN — regenerate ONLY on a deliberate model-revision bump.
    // Reference values from the pinned revision's own run.
    let expected: [f32; 4] = [0.19502874, 0.33672202, 0.2895038, 0.38847142];
    for (i, (got, &want)) in v.iter().zip(expected.iter()).enumerate() {
        assert!(
            (got - want).abs() < 1e-5,
            "float component {i}: got {got}, want {want}"
        );
    }
}

/// Provider identity getters return the canonical constants.
#[test]
#[ignore = "requires model weights: set MOOT_CANDLE_MODEL_DIR to a directory holding them"]
fn model_id_and_version_return_canonical_values() {
    if !weights_present() {
        eprintln!("SKIP: model weights absent");
        return;
    }
    let p = CandleNLProvider::load(&model_dir()).unwrap();
    assert_eq!(p.model_id(), MODEL_ID);
    assert_eq!(p.model_version(), MODEL_VERSION);
}
