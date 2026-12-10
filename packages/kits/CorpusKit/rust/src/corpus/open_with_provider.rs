// open_with_provider.rs: `Corpus::open_with_provider`, the test-only constructor (test-seams).

use super::*;

impl Corpus {
    /// Test-only constructor that accepts an `EmbeddingProvider` directly.
    ///
    /// Allows test suites
    /// to inject a custom provider (e.g. one whose `embed_float` always errors) so
    /// the `UnavailableProviderOptOut` path can be force-tested without modifying
    /// production code. Available only when the `test-seams` feature is enabled.
    #[cfg(any(test, feature = "test-seams"))]
    pub fn open_with_provider(
        storage: Arc<dyn Storage>,
        provider: Box<dyn EmbeddingProvider>,
    ) -> CorpusKitResult<Self> {
        storage
            .migrate(&BundleStore::schema_declaration())
            .map_err(|e| CorpusKitError::StoreUnavailable(e.to_string()))?;
        // SECURITY: same ledger rename as `open_many` — the legacy VectorKit
        // row moves to SynapseKit before the vector ladder runs.
        VectorStore::prepare_schema_ledger(storage.as_ref())
            .map_err(|e| CorpusKitError::StoreUnavailable(format!("{:?}", e)))?;
        storage
            .migrate(&VectorStore::schema_declaration())
            .map_err(|e| CorpusKitError::StoreUnavailable(format!("{:?}", e)))?;
        storage
            .migrate(&BasisStore::schema_declaration())
            .map_err(|e| CorpusKitError::StoreUnavailable(e.to_string()))?;
        // Maintained-counts table. Created via `migrate` so the other schemas'
        // version gates do not skip it.
        storage
            .migrate(&CorpusProviderCountsStore::schema_declaration())
            .map_err(|e| CorpusKitError::StoreUnavailable(e.to_string()))?;
        // Additive removed-sources table: created via migrate like the others.
        storage
            .migrate(&RemovedSourceStore::schema_declaration())
            .map_err(|e| CorpusKitError::StoreUnavailable(e.to_string()))?;
        // The erasure-record table (S-211), as in `open_many`.
        storage
            .migrate(&CorpusErasureStore::schema_declaration())
            .map_err(|e| CorpusKitError::StoreUnavailable(e.to_string()))?;

        let bundle_store = BundleStore::new(Arc::clone(&storage));
        // The open-time root recompute, as in `open_many`.
        bundle_store.recompute_all_corpus_merkle_roots()?;
        storage.migrate(&CorpusSyncEngineStateStore::schema_declaration())
            .map_err(|e| CorpusKitError::StoreUnavailable(e.to_string()))?;
        let erasure_store = CorpusErasureStore::new(Arc::clone(&storage));
        let estate_clocks = EstateClocks::shared(&storage)?;
        // The chunk clock seeds above every chunk and every held erasure stamp.
        estate_clocks.seed_chunks(&bundle_store, &erasure_store)?;
        // One store per storage instance: see `open_with_policy` in content_engine/open_with_policy.rs.
        let vector_store = VectorStore::shared_for(
            Arc::clone(&storage),
            VectorStore::default_sidecar_path(&storage),
        )
        .map_err(crate::error::shared_store_open_error)?;
        let basis_store = BasisStore::new(Arc::clone(&storage));
        let counts_store = CorpusProviderCountsStore::new(Arc::clone(&storage));
        let removed_source_store = RemovedSourceStore::new(Arc::clone(&storage));

        // Open the durable InvertedIndexStore (same pattern as open_many).
        let inverted_index = InvertedIndexStore::open_for_storage(&storage)
            .map_err(|e| CorpusKitError::StoreUnavailable(e.to_string()))?;

        // Warm-load chunk_source_map via bundle_store.chunk_source_pairs(), which reads full chunk rows.
        let pairs = bundle_store.chunk_source_pairs()?;
        let mut initial_csm = std::collections::HashMap::with_capacity(pairs.len());
        for (uuid, source_id) in pairs {
            initial_csm.insert(uuid, source_id);
        }

        // The test seam receives a plain Box<dyn EmbeddingProvider>; Rust has no
        // runtime downcast to a trait object, so an injected provider is always
        // held as Plain (non-trainable). Load-on-open does not apply here. Cache
        // the provider modelID for `model_id()`. The injected provider becomes
        // the corpus's single (default) slot — N=1.
        let model_id = provider.model_id().to_string();

        let corpus = Corpus {
            storage: Arc::clone(&storage),
            bundle_store,
            estate_clocks,
            inverted_index,
            chunk_source_map: Mutex::new(initial_csm),
            vector_store,
            basis_store,
            counts_store,
            removed_source_store,
            slots: vec![ProviderSlot {
                handle: Mutex::new(ProviderHandle::Plain(provider)),
                // The injected test provider is Plain (non-trainable) — no fresh
                // blob, no maintained-counts accumulator.
                fresh_basis_blob: None,
                counts: Mutex::new(None),
                model_id,
                basis_digest: Mutex::new("stateless@test".to_string()),
            }],
            ingest_queue: Mutex::new(None),
            encode_speed: Mutex::new(EncodeSpeed::Foreground),
            on_encoded: Mutex::new(None),
            // Sanctioned outermost real-clock default; tests inject with `with_drain_clock`.
            drain_clock: Arc::new(std::time::SystemTime::now),
            refused_ingest: Mutex::new(BTreeMap::new()),
            #[cfg(any(test, feature = "test-seams"))]
            ingest_failure_hook: Mutex::new(None),
            #[cfg(any(test, feature = "test-seams"))]
            forced_float_error: Mutex::new(None),
            training_path_decisions: Mutex::new(BTreeMap::new()),
        };

        corpus.reconcile_erasure_derived_state()?;
        Ok(corpus)
    }
}
