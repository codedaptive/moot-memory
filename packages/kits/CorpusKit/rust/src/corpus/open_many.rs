// open_many.rs: `Corpus::open_many`, the N-provider constructor.

use super::*;

impl Corpus {
    /// Construct an N-provider Corpus against a PersistenceKit Storage.
    ///
    /// Builds one ordered provider slot per element of `models`, each keyed by
    /// its `model_id`. `models[0]` becomes the DEFAULT signal that the
    /// single-signal entry points delegate to. Every fan-out operation (ingest
    /// embed, reindex train, remove, destroy) runs across all slots, each under
    /// its own model_id — the VectorStore/BasisStore are already keyed by
    /// (model_id, model_version), so N providers' rows coexist with no schema
    /// change.
    ///
    /// - `storage`: A `Arc<dyn Storage>` instance (schemas applied here).
    /// - `models`: One or more embedding model configurations, in priority
    ///   order. Must be non-empty, else `InvalidConfiguration`; `models[0]` is the
    ///   default signal. Distinct `model_id`s are expected — two slots with the
    ///   same model_id would key the same vector/basis rows and is a caller error.
    pub fn open_many(
        storage: Arc<dyn Storage>,
        models: Vec<EmbeddingModelConfig>,
    ) -> CorpusKitResult<Self> {
        if models.is_empty() {
            return Err(CorpusKitError::InvalidConfiguration(
                "Corpus requires at least one embedding model".into(),
            ));
        }

        // Each schema goes through `migrate`, which always runs the migrations
        // regardless of the stored version. `open` would version-gate a second
        // schema away when both kits are at version 1, leaving the vectors table
        // unregistered on InMemory storage.
        storage
            .migrate(&BundleStore::schema_declaration())
            .map_err(|e| CorpusKitError::StoreUnavailable(e.to_string()))?;
        // SECURITY: the vector ledger row is keyed by the SynapseKit id. Migrating
        // under that id without first moving a legacy VectorKit-keyed row would
        // replay the ladder from version 0 and fold every row's generation to 0.
        // `prepare_schema_ledger` moves the legacy row first. A conflicted ledger
        // (rows under both ids) is left as it is with one warning and the estate
        // still opens. The migrate below reads its ladder position from the
        // current-id row, so nothing replays.
        VectorStore::prepare_schema_ledger(storage.as_ref())
            .map_err(|e| CorpusKitError::StoreUnavailable(format!("{:?}", e)))?;
        storage
            .migrate(&VectorStore::schema_declaration())
            .map_err(|e| CorpusKitError::StoreUnavailable(format!("{:?}", e)))?;
        // Basis-persistence table. Applied via `migrate` so the other schemas'
        // version gates do not skip it.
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
        // The erasure-record table (S-211), beside the removed-sources table.
        storage
            .migrate(&CorpusErasureStore::schema_declaration())
            .map_err(|e| CorpusKitError::StoreUnavailable(e.to_string()))?;

        let bundle_store = BundleStore::new(Arc::clone(&storage));
        // Every source's root is recomputed at open, as the Swift Corpus init does: chunks a
        // sync engine applied row by row carry no rollup. A fully scrubbed source reads
        // NULL; newer live chunks still contribute to its root.
        bundle_store.recompute_all_corpus_merkle_roots()?;
        storage.migrate(&CorpusSyncEngineStateStore::schema_declaration())
            .map_err(|e| CorpusKitError::StoreUnavailable(e.to_string()))?;
        let erasure_store = CorpusErasureStore::new(Arc::clone(&storage));
        let estate_clocks = EstateClocks::shared(&storage)?;
        // The chunk clock seeds above every chunk and every held erasure stamp.
        estate_clocks.seed_chunks(&bundle_store, &erasure_store)?;
        // The binary resident array persists in the conventional `.vectors.vec`
        // sidecar beside the SQLite file (`default_sidecar_path`; None for
        // non-file backends, which then hold the array in memory only). The
        // SQLite table remains the durable source of truth: on open the sidecar
        // is loaded when its live_count matches the serving-generation binary
        // row count, otherwise rebuilt from the table on the first find_nearest.
        // One store per storage instance: see `open_with_policy` in content_engine/open_with_policy.rs.
        let vector_store = VectorStore::shared_for(
            Arc::clone(&storage),
            VectorStore::default_sidecar_path(&storage),
        )
        .map_err(crate::error::shared_store_open_error)?;
        let basis_store = BasisStore::new(Arc::clone(&storage));
        let counts_store = CorpusProviderCountsStore::new(Arc::clone(&storage));
        let removed_source_store = RemovedSourceStore::new(Arc::clone(&storage));

        // Open the durable InvertedIndexStore: its iix_* tables are migrated
        // onto this storage and written through it. The BM25 index is built
        // from them on the first query — O(terms + docs), no chunk body scan.
        let inverted_index = InvertedIndexStore::open_for_storage(&storage)
            .map_err(|e| CorpusKitError::StoreUnavailable(e.to_string()))?;

        // Warm-load chunk_source_map via bundle_store.chunk_source_pairs(), which
        // reads full chunk rows (text included) and keeps only id and source_id.
        let pairs = bundle_store.chunk_source_pairs()?;
        let mut initial_csm = std::collections::HashMap::with_capacity(pairs.len());
        for (uuid, source_id) in pairs {
            initial_csm.insert(uuid, source_id);
        }

        // Build one slot per model: handle, load-on-open, fresh blob and cached modelID.
        let mut slots: Vec<ProviderSlot> = Vec::with_capacity(models.len());
        for model in models {
            slots.push(Self::build_slot(model, &basis_store, &counts_store)?);
        }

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
            slots,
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
