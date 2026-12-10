use super::*;

// MARK: - Deduplication

#[test]
fn dedup_reingest_is_idempotent() {
    let _guard = shared_lock();
    let corpus = make_corpus();
    let text = "Idempotent deduplication test — unique wording for this fixture.";
    corpus.ingest(text, "doc-dedup", NOW_MILLIS).unwrap();
    let count_after_first = corpus.count().unwrap();
    corpus.ingest(text, "doc-dedup", NOW_MILLIS).unwrap();
    let count_after_second = corpus.count().unwrap();
    assert_eq!(
        count_after_first, count_after_second,
        "re-ingesting same text must be idempotent (content-addressed chunks)"
    );
}

// MARK: - FloatLaneOutcome — observable degradation contract
//
// These tests live in float_lane_tests/.

// MARK: - CandleNL provider round-trip
//
// `CandleNL` is the host-supplied `EmbeddingProvider` case. These tests use
// a stub provider to prove the facade wires the provider correctly: ingest +
// recall succeed and the float lane is AVAILABLE.

#[test]
fn candle_nl_round_trip_ingest_and_recall() {
    let _guard = shared_lock();
    let corpus = make_corpus_candle_nl();
    corpus
        .ingest(
            "Swift and Rust both ship from one substrate with shared test vectors.",
            "doc-parity",
            NOW_MILLIS,
        )
        .expect("ingest must succeed under a CandleNL provider");
    let results = corpus
        .recall("shared substrate", 5, NOW_MILLIS)
        .expect("recall must succeed");
    assert!(!results.is_empty(), "CandleNL provider recall must return results");
}

// ── Farthest (anti-similarity) ─────────────────

#[test]
fn candle_nl_provider_constructs_and_indexes_content() {
    let _guard = shared_lock();
    let config = EstateConfiguration::new(Uuid::new_v4(), BackendConfiguration::InMemory);
    let storage: Arc<dyn Storage> = Arc::new(InMemoryStorage::new(config));
    let corpus = Corpus::open(
        storage,
        EmbeddingModelConfig::CandleNL { provider: Box::new(FakeVectorProvider { dim: 384 }) },
    )
    .expect("CandleNL config must open");
    corpus.ingest("content", "src", NOW_MILLIS).expect("ingest must succeed");
    assert_eq!(corpus.count().expect("count must succeed"), 1);
}

// ── Legacy Corpus model list (R-14 / K-283) ─────

/// R-14 twin of Swift `legacyCorpusRejectsEmptyModelsAsInvalidConfiguration`.
/// An empty model list is a configuration error, not a store failure.
#[test]
fn legacy_corpus_rejects_empty_models_as_invalid_configuration() {
    let _guard = shared_lock();
    let config = EstateConfiguration::new(Uuid::new_v4(), BackendConfiguration::InMemory);
    let storage: Arc<dyn Storage> = Arc::new(InMemoryStorage::new(config));
    let expected = CorpusKitError::InvalidConfiguration(
        "Corpus requires at least one embedding model".to_string(),
    );
    match Corpus::open_many(storage, vec![]) {
        Err(actual) if actual == expected => {}
        Err(other) => panic!(
            "Corpus::open_many with no models must fail with {expected:?}, got {other:?}"
        ),
        Ok(_) => panic!("Corpus::open_many with no models must refuse to open, got Ok"),
    }
}
