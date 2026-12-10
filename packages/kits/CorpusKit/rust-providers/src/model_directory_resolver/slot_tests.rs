//! Slot search and vocabulary verification: the configured directory, the
//! installed share, their order, and the integrity sentinel.

use std::fs;
use std::path::PathBuf;

use crate::EncoderModelSeed;

use super::cross_encoder_model_id::{CROSS_ENCODER_MODEL_ID, CROSS_ENCODER_TOKENIZER_HASH};
use super::model_dir_for::{model_dir_for, model_dir_for_executable};
use super::test_support::{fixture_executable, tempdir, write_model_directory};

/// The static table's cross-encoder identity is the profile's, both
/// strings; a drift here would make the resolver skip the packaged
/// classifier silently.
#[test]
fn cross_encoder_constants_equal_the_profile() {
    let profile = corpus_kit::encoder::CrossEncoderProfile::minilm_l6();
    assert_eq!(CROSS_ENCODER_MODEL_ID, profile.model_id);
    assert_eq!(CROSS_ENCODER_TOKENIZER_HASH, profile.tokenizer_hash);
    assert_eq!(
        model_dir_for(CROSS_ENCODER_MODEL_ID, &tempdir()),
        None,
        "an empty data directory resolves nothing"
    );
}

/// The active seed is discoverable from the configured directory without a
/// second tokenizer-hash constant. Arctic and MiniLM share this vocabulary;
/// the filename map remains model-specific.
#[test]
fn seeded_arctic_configured_slot_resolves() {
    assert_eq!(EncoderModelSeed::MODEL_ID, "arctic-embed-s-w60");
    let tmp = tempdir();
    let model_dir = tmp.join("models").join(EncoderModelSeed::MODEL_ID);
    write_model_directory(&model_dir, EncoderModelSeed::MODEL_ID);

    assert_eq!(
        model_dir_for(EncoderModelSeed::MODEL_ID, &tmp),
        Some(model_dir)
    );
}

/// The normal packaged share slot discovers the seeded Arctic model.
#[test]
fn seeded_arctic_installed_share_slot_resolves() {
    let tmp = tempdir();
    let exe_dir = tmp.join("bin");
    fs::create_dir_all(&exe_dir).unwrap();
    let model_dir = tmp
        .join("share")
        .join("mootx01")
        .join("models")
        .join(EncoderModelSeed::MODEL_ID);
    write_model_directory(&model_dir, EncoderModelSeed::MODEL_ID);

    assert_eq!(
        model_dir_for_executable(
            EncoderModelSeed::MODEL_ID,
            &tmp.join("empty-data"),
            Some(&fixture_executable(&exe_dir.join("mootx01"))),
        ),
        Some(model_dir.canonicalize().unwrap())
    );
}

/// A valid configured copy shadows a valid installed share, preserving slot order.
#[test]
fn seeded_arctic_configured_precedes_installed_share() {
    let tmp = tempdir();
    let data_dir = tmp.join("data");
    let configured = data_dir.join("models").join(EncoderModelSeed::MODEL_ID);
    write_model_directory(&configured, EncoderModelSeed::MODEL_ID);
    let exe_dir = tmp.join("bin");
    fs::create_dir_all(&exe_dir).unwrap();
    let installed = tmp
        .join("share")
        .join("mootx01")
        .join("models")
        .join(EncoderModelSeed::MODEL_ID);
    write_model_directory(&installed, EncoderModelSeed::MODEL_ID);

    assert_eq!(
        model_dir_for_executable(EncoderModelSeed::MODEL_ID, &data_dir, Some(&fixture_executable(&exe_dir.join("mootx01")))),
        Some(configured)
    );
}

#[test]
fn seeded_arctic_missing_required_file_returns_none() {
    let tmp = tempdir();
    let model_dir = tmp.join("models").join(EncoderModelSeed::MODEL_ID);
    write_model_directory(&model_dir, EncoderModelSeed::MODEL_ID);
    fs::remove_file(model_dir.join("model.safetensors")).unwrap();

    assert_eq!(
        model_dir_for_executable(EncoderModelSeed::MODEL_ID, &tmp, None),
        None
    );
}

#[test]
fn seeded_arctic_vocab_mismatch_returns_none() {
    let tmp = tempdir();
    let model_dir = tmp.join("models").join(EncoderModelSeed::MODEL_ID);
    write_model_directory(&model_dir, EncoderModelSeed::MODEL_ID);
    fs::write(model_dir.join("vocab.txt"), b"wrong-vocab").unwrap();

    assert_eq!(
        model_dir_for_executable(EncoderModelSeed::MODEL_ID, &tmp, None),
        None
    );
}

/// Build a scratch model directory with valid files and verify the
/// resolver returns it.
///
/// Failure mode: resolver returns None for a valid directory, meaning
/// the candle provider never loads and recall stays lexical-only.
#[test]
fn resolver_finds_directory_with_correct_vocab() {
    let tmp = tempdir();
    let model_dir = tmp.join("models").join("minilm-l6-v2-w60");
    fs::create_dir_all(&model_dir).unwrap();

    // Write a vocab.txt whose sha256 matches the known hash. The known hash is a
    // constant, so the test copies the real vocab fixture (the same bytes the
    // bundled model ships) and skips when it is absent.
    let hf_vocab = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../Tests/Fixtures/encoder-models/minilm-l6-v2-w60/vocab.txt");
    if !hf_vocab.exists() {
        // Fixture absent on this runner — skip without failing.
        eprintln!("SKIP: fixture vocab absent; skipping resolver integration test");
        return;
    }
    let vocab_bytes = fs::read(&hf_vocab).unwrap();
    fs::write(model_dir.join("vocab.txt"), &vocab_bytes).unwrap();

    // Placeholder required files.
    for f in &["config.json", "tokenizer.json", "model.safetensors"] {
        fs::write(model_dir.join(f), b"placeholder").unwrap();
    }

    let result = model_dir_for("minilm-l6-v2-w60", &tmp);
    assert!(
        result.is_some(),
        "resolver must return Some for a directory with a valid vocab"
    );
}

/// A corrupted vocab.txt causes the resolver to return None.
///
/// Failure mode: resolver returns a directory despite sha256 mismatch,
/// causing the encoder to tokenise with a wrong vocabulary.
#[test]
fn corrupted_vocab_returns_none() {
    let tmp = tempdir();
    let model_dir = tmp.join("models").join("minilm-l6-v2-w60");
    fs::create_dir_all(&model_dir).unwrap();
    // Wrong bytes — sha256 will not match.
    fs::write(model_dir.join("vocab.txt"), b"not-a-real-vocab").unwrap();
    for f in &["config.json", "tokenizer.json", "model.safetensors"] {
        fs::write(model_dir.join(f), b"placeholder").unwrap();
    }

    let result = model_dir_for("minilm-l6-v2-w60", &tmp);
    assert!(
        result.is_none(),
        "resolver must return None when vocab.txt sha256 does not match"
    );
}

/// A missing configured directory returns None without panicking.
///
/// Failure mode: resolver panics or returns a path to a non-existent directory.
#[test]
fn missing_directory_returns_none() {
    let tmp = tempdir();
    // No models/ subdirectory at all.
    let result = model_dir_for("minilm-l6-v2-w60", &tmp);
    assert!(
        result.is_none(),
        "resolver must return None when the model directory does not exist"
    );
}

/// A fresh-install layout under a fixture home: the CLI at
/// `.mootx01/bin/mootx01`, the daemon provider bundle beside it, and the
/// span encoder installed in `.mootx01/share/mootx01/models`. Asked from the
/// bundle's executable and from the CLI's, the resolver answers the
/// installed copy.
#[test]
fn fresh_install_bundle_and_cli_find_the_installed_share() {
    let home = tempdir();
    let bin = home.join(".mootx01").join("bin");
    let cli = fixture_executable(&bin.join("mootx01"));
    let bundle_exe = fixture_executable(
        &bin.join("Mootx01DaemonProvider.app").join("Contents").join("MacOS").join("Mootx01DaemonProvider"),
    );
    let installed = home.join(".mootx01").join("share").join("mootx01").join("models")
        .join(EncoderModelSeed::MODEL_ID);
    write_model_directory(&installed, EncoderModelSeed::MODEL_ID);
    let empty_config = home.join("config");

    let expected = Some(installed.canonicalize().unwrap());
    assert_eq!(model_dir_for_executable(EncoderModelSeed::MODEL_ID, &empty_config, Some(&bundle_exe)), expected);
    assert_eq!(model_dir_for_executable(EncoderModelSeed::MODEL_ID, &empty_config, Some(&cli)), expected);
}

/// With no installed copy the model is missing, even when a valid copy sits
/// inside the bundle at `Contents/share/mootx01/models/<id>`: the resolver
/// never reads a path inside the bundle.
#[test]
fn no_installed_copy_is_missing_never_the_bundle_interior() {
    let home = tempdir();
    let bin = home.join(".mootx01").join("bin");
    let contents = bin.join("Mootx01DaemonProvider.app").join("Contents");
    let bundle_exe = fixture_executable(&contents.join("MacOS").join("Mootx01DaemonProvider"));
    let inside = contents.join("share").join("mootx01").join("models").join(EncoderModelSeed::MODEL_ID);
    write_model_directory(&inside, EncoderModelSeed::MODEL_ID);

    assert_eq!(
        model_dir_for_executable(EncoderModelSeed::MODEL_ID, &home.join("config"), Some(&bundle_exe)),
        None
    );
}
