//! The BERT WordPiece pipeline against the shared reference vector
//! `packages/kits/CorpusKit/Tests/Conformance/wordpiece_reference_v1.json`.
//!
//! The vector's ids come from the `tokenizers` crate (the tokenizer the span
//! encoder's `tokenizer.json` runs through: BertNormalizer, BertPreTokenizer,
//! WordPiece, `[CLS] $A [SEP]`). This test rebuilds that tokenizer from the
//! vector's `tokenizer_config` (copied verbatim from the Arctic span encoder's
//! `tokenizer.json`, vocabulary omitted) over the repository's vendored
//! `vocab.txt`, whose sha256 the vector pins, and asserts every case's ids.
//! Swift `WordPieceReferenceTests` asserts the same ids from the same
//! file, so the two ports cannot drift apart without one of them failing.
//!
//! The reference tokenizer runs with `encode_special_tokens` on: literal
//! special-token text in the input ("[SEP]", "[CLS]", "[MASK]", "[PAD]",
//! "[UNK]") is ordinary text, which is how Swift reads it and how both Rust
//! product loaders configure the crate. Only the `[CLS]` / `[SEP]` the
//! post-processor adds are special ids.
//!
//! `every_case_matches_the_reference_ids` assembles the tokenizer here, so it
//! pins the reference side (crate version, config, vocab).
//! `product_loaders_match_the_reference_ids`
//! (candle feature) writes the same `tokenizer.json` to disk and reads it
//! through the span encoder's `span_tokenizer` and the cross encoder's
//! `pair_tokenizer`, so a loader that stops configuring the crate this way
//! fails here.
//!
//! Failure modes: a vocabulary swap (the sha256 check), a config edit that
//! changes the clean / CJK / accent / lowercase / split rules, a crate
//! upgrade that changes the reference behaviour.

use std::path::{Path, PathBuf};
use std::str::FromStr;

use sha2::{Digest, Sha256};
use tokenizers::Tokenizer;

use crate::scratch;
use scratch::ScratchDir;

#[derive(serde::Deserialize)]
struct Case {
    name: String,
    text: String,
    ids: Vec<u32>,
}

#[derive(serde::Deserialize)]
struct Vector {
    vocab_sha256: String,
    tokenizer_config: serde_json::Value,
    cases: Vec<Case>,
}

/// `CorpusKit/` from this crate's manifest directory (`CorpusKit/rust-providers/`).
fn corpus_kit_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap().to_path_buf()
}

fn load_vector() -> Vector {
    let path = corpus_kit_dir().join("Tests/Conformance/wordpiece_reference_v1.json");
    let text = std::fs::read_to_string(&path)
        .unwrap_or_else(|e| panic!("failed to read {}: {e}", path.display()));
    serde_json::from_str(&text).unwrap_or_else(|e| panic!("failed to parse {}: {e}", path.display()))
}

/// The vendored vocabulary the Swift test bundle also loads. Missing or a
/// different hash fails the test: the pinned ids are only meaningful over the
/// exact vocabulary they were generated with.
fn load_vocab(expected_sha256: &str) -> Vec<String> {
    let path = corpus_kit_dir().join("Tests/Fixtures/encoder-models/minilm-l6-v2-w60/vocab.txt");
    let bytes = std::fs::read(&path).unwrap_or_else(|e| panic!("failed to read {}: {e}", path.display()));
    let digest: String = Sha256::digest(&bytes).iter().map(|b| format!("{b:02x}")).collect();
    assert_eq!(digest, expected_sha256, "{} is not the vocabulary the vector was generated with", path.display());
    String::from_utf8(bytes).expect("vocab.txt is UTF-8").lines().map(str::to_owned).collect()
}

/// The reference `tokenizer.json`: the vector's `tokenizer_config` with the
/// vocabulary inserted as `model.vocab` (piece to line index).
fn reference_tokenizer_json(vector: &Vector) -> String {
    let vocab = load_vocab(&vector.vocab_sha256);
    let mut config = vector.tokenizer_config.clone();
    let table: serde_json::Map<String, serde_json::Value> = vocab
        .iter()
        .enumerate()
        .map(|(id, piece)| (piece.clone(), serde_json::Value::from(id as u64)))
        .collect();
    config["model"]["vocab"] = serde_json::Value::Object(table);
    config.to_string()
}

/// The reference tokenizer: the reference `tokenizer.json` deserialised
/// through the same `Tokenizer` path the product uses for a shipped file, with
/// literal special-token text read as ordinary text.
fn reference_tokenizer(vector: &Vector) -> Tokenizer {
    let mut tokenizer = Tokenizer::from_str(&reference_tokenizer_json(vector))
        .unwrap_or_else(|e| panic!("building the reference tokenizer: {e}"));
    tokenizer.set_encode_special_tokens(true);
    tokenizer
}

#[test]
fn every_case_matches_the_reference_ids() {
    let vector = load_vector();
    assert!(!vector.cases.is_empty(), "vector has no cases");
    let tokenizer = reference_tokenizer(&vector);
    let mismatches: Vec<String> = vector
        .cases
        .iter()
        .filter_map(|case| {
            let ids = tokenizer
                .encode(case.text.as_str(), true)
                .unwrap_or_else(|e| panic!("{}: encode failed: {e}", case.name))
                .get_ids()
                .to_vec();
            (ids != case.ids).then(|| format!("{}: got {ids:?}, expected {:?}", case.name, case.ids))
        })
        .collect();
    assert!(mismatches.is_empty(), "reference id mismatches:\n{}", mismatches.join("\n"));
}

/// The product loaders over the reference `tokenizer.json` written to a model
/// directory: the span encoder's single-text ids equal every case's ids, and
/// the cross encoder's pair ids for (case text, "x") begin with them
/// (`[CLS] A [SEP]`, then `x [SEP]`). The literal special-token cases fail
/// here if either loader lets the crate turn user text into special ids.
#[cfg(feature = "candle")]
#[test]
fn product_loaders_match_the_reference_ids() {
    use corpus_kit_providers::candle_pair_scorer::{encode_pair, pair_tokenizer};
    use corpus_kit_providers::candle_provider::span_tokenizer;

    let vector = load_vector();
    let dir = ScratchDir::new("wordpiece-product-loaders");
    std::fs::write(dir.join("tokenizer.json"), reference_tokenizer_json(&vector)).unwrap();
    let span = span_tokenizer(&dir, 512).unwrap();
    let pair = pair_tokenizer(&dir, 512).unwrap();
    let mut mismatches = Vec::new();
    for case in &vector.cases {
        let ids = span.encode(case.text.as_str(), true)
            .unwrap_or_else(|e| panic!("{}: span encode failed: {e}", case.name)).get_ids().to_vec();
        if ids != case.ids { mismatches.push(format!("span {}: got {ids:?}, expected {:?}", case.name, case.ids)); }
        let (pair_ids, _) = encode_pair(&pair, &case.text, "x")
            .unwrap_or_else(|e| panic!("{}: pair encode failed: {e}", case.name));
        if !pair_ids.starts_with(&case.ids) {
            mismatches.push(format!("pair {}: got {pair_ids:?}, expected prefix {:?}", case.name, case.ids));
        }
    }
    assert!(mismatches.is_empty(), "product loader id mismatches:\n{}", mismatches.join("\n"));
}
