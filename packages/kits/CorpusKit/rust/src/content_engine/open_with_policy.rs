// One function of 190 lines; it stays whole under the small-files conversion's no-logic-change rule.

use super::*;

impl CorpusContentEngine {
    pub(super) fn open_with_policy(
        storage: Arc<dyn Storage>,
        configuration: CorpusContentConfiguration,
        source: Arc<dyn CorpusContentSource>,
        models: Vec<EmbeddingModelConfig>,
        readonly: bool,
    ) -> CorpusKitResult<Self> {
        if models.is_empty() {
            return Err(CorpusKitError::InvalidConfiguration(
                "CorpusContentEngine requires at least one embedding model".into(),
            ));
        }
        let profile = match configuration.mode() {
            CorpusOperatingMode::Standalone => {
                #[cfg(feature = "standalone-passages")]
                {
                    let passages = matches!(
                        configuration.index_unit(),
                        CorpusIndexUnitPolicy::TokenWindows { .. }
                    );
                    standalone_declaration(passages)
                }
                #[cfg(not(feature = "standalone-passages"))]
                {
                    standalone_declaration(false)
                }
            }
            CorpusOperatingMode::Attached => attached_declaration(),
        };
        if readonly {
            // A storage instance reads and writes only the tables declared on it.
            // `open_existing` registers each declaration on this instance without
            // DDL or ledger writes, and refuses a ledger version other than the
            // declaration's or a table missing from disk or differing in layout
            // (the Swift frozen open does the same, `CorpusContentEngine.swift`).
            // It runs before any read below, the passages fingerprint included.
            for declaration in [
                profile,
                VectorStore::schema_declaration(),
                VectorRepresentationClaims::schema_declaration(),
            ] {
                storage.open_existing(&declaration).map_err(|e| {
                    CorpusKitError::StoreUnavailable(format!(
                        "read-only corpus open requires the existing {} schema {}: {e:?}. Open writable to upgrade first",
                        declaration.kit_id, declaration.version
                    ))
                })?;
            }
            #[cfg(feature = "standalone-passages")]
            if configuration.mode() == CorpusOperatingMode::Standalone {
                use crate::index_configuration_store::{CorpusIndexConfigurationStore, policy_fingerprint};
                let existing = CorpusIndexConfigurationStore::new(Arc::clone(&storage)).fingerprint()?;
                if existing.as_deref() != Some(policy_fingerprint(configuration.index_unit()).as_str()) {
                    return Err(CorpusKitError::InvalidConfiguration(
                        "read-only corpus open requires an existing matching index policy".into(),
                    ));
                }
            }
        } else {
            storage
                .migrate(&profile)
                .map_err(|e| CorpusKitError::StoreUnavailable(format!("{e:?}")))?;
            #[cfg(feature = "standalone-passages")]
            if configuration.mode() == CorpusOperatingMode::Standalone {
                crate::index_configuration_store::CorpusIndexConfigurationStore::new(Arc::clone(
                    &storage,
                ))
                .bind(configuration.index_unit())?;
            }
            // SECURITY: the vector-tier ledger rows (store and claims) are keyed by their
            // ids. Migrating under the current ids without moving those rows replays both
            // ladders from version 0: the vector ladder folds every row's generation to 0.
            // Both id renames run first; a conflicted ledger (rows under both ids) is left
            // as it is with one warning and the estate still opens. Each migrate below reads
            // its ladder position from the current-id row, so nothing replays.
            VectorStore::prepare_schema_ledger(storage.as_ref())
                .map_err(|e| CorpusKitError::StoreUnavailable(format!("{e:?}")))?;
            storage
                .migrate(&VectorStore::schema_declaration())
                .map_err(|e| CorpusKitError::StoreUnavailable(format!("{e:?}")))?;
            VectorRepresentationClaims::prepare_schema_ledger(storage.as_ref())
                .map_err(|e| CorpusKitError::StoreUnavailable(format!("{e:?}")))?;
            storage
                .migrate(&VectorRepresentationClaims::schema_declaration())
                .map_err(|e| CorpusKitError::StoreUnavailable(format!("{e:?}")))?;

        }
        // The keyword postings live in the estate tables the profile declared
        // above and are written through this same storage.
        let inverted_index = if readonly {
            InvertedIndexStore::open_readonly_for_storage(&storage)
                .map_err(|e| CorpusKitError::StoreUnavailable(format!("{e:?}")))?
        } else {
            InvertedIndexStore::new(Arc::clone(&storage))
        };
        // One store per storage instance, shared by every opener of this
        // function (`open` and `open_readonly`). The registry key is the storage
        // object, not the path: a Corpus or another engine over this storage
        // gets the same VectorStore, and two storage instances over one file get
        // two. Every holder shares that store's deferred-index bracket:
        // `begin_deferred_index` inside an open bracket is a no-op,
        // `publish_resident_index` ends the bracket for all holders, and a delete
        // or replace through any holder first publishes an open dirty bracket,
        // which ends it for all holders. The schema is migrated above (a
        // read-only open checks it compatible above instead), so this is
        // `shared_for`, not `open_shared`. A sidecar that differs from the live
        // store's is refused and maps to `InvalidConfiguration`.
        let vector_store = VectorStore::shared_for(
            Arc::clone(&storage),
            VectorStore::default_sidecar_path(&storage),
        )
        .map_err(crate::error::shared_store_open_error)?;
        let basis_store = BasisStore::new(Arc::clone(&storage));
        let counts_store = CorpusProviderCountsStore::new(Arc::clone(&storage));
        let index_state = CorpusIndexStateStore::new(Arc::clone(&storage));
        // Read the global basis-generation counter into the in-memory cache. A
        // missing singleton row reads as 0, the default the per-row bitmap field carries.
        let initial_basis_generation = index_state.basis_generation().unwrap_or(0);
        let coverage_store =
            crate::provider_coverage_store::CorpusProviderCoverageStore::new(Arc::clone(&storage));
        let provider_configuration_store =
            crate::provider_configuration_store::CorpusProviderConfigurationStore::new(Arc::clone(
                &storage,
            ));
        let claims = VectorRepresentationClaims::new(Arc::clone(&storage));

        let mut slots = Vec::with_capacity(models.len());
        for model in models {
            slots.push(Corpus::build_slot(model, &basis_store, &counts_store)?);
        }

        let estate_clocks = crate::estate_clock::EstateClocks::shared(&storage)?;
        let engine = CorpusContentEngine {
            estate_clocks,
            storage,
            configuration,
            source,
            inverted_index,
            vector_store,
            basis_store,
            counts_store,
            index_state,
            coverage_store,
            provider_configuration_store,
            claims,
            slots,
            queue_state: Mutex::new(None),
            drain_progress: AtomicU64::new(0),
            drain_busy_failure: AtomicU64::new(0),
            counts_reload_required: AtomicBool::new(false),
            #[cfg(feature = "test-seams")]
            bm25_query_invocation_count: std::sync::atomic::AtomicUsize::new(0),
            counts_commit_lock: Mutex::new(()),
            reindex_pass: Mutex::new(()),
            #[cfg(feature = "test-seams")]
            reindex_pass_waiters: std::sync::atomic::AtomicUsize::new(0),
            #[cfg(feature = "test-seams")]
            reindex_pass_tries: std::sync::atomic::AtomicUsize::new(0),
            on_encoded: Mutex::new(None),
            // Sanctioned outermost real-clock default; tests inject with `with_drain_clock`.
            drain_clock: Arc::new(SystemTime::now),
            encode_speed: Mutex::new(EncodeSpeed::Foreground),
            ingest_failure_hook: Mutex::new(None),
            blocked_content: Mutex::new(HashMap::new()),
            forced_float_error: Mutex::new(None),
            #[cfg(feature = "canonical-test-seams")]
            forced_float_provider_opt_out: AtomicBool::new(false),
            train_fault_after_model: Mutex::new(None),
            train_fault_before_commit_model: Mutex::new(None),
            #[cfg(feature = "test-seams")]
            reindex_kill_before_publish: AtomicBool::new(false),
            #[cfg(feature = "test-seams")]
            reindex_killed: AtomicBool::new(false),
            #[cfg(feature = "test-seams")]
            before_reindex_publish: Mutex::new(None),
            #[cfg(feature = "test-seams")]
            before_settle_gate: Mutex::new(None),
            #[cfg(feature = "test-seams")]
            publish_busy_refusals: AtomicU64::new(0),
            backfill_fault_hook: Mutex::new(None),
            current_basis_generation: AtomicI64::new(initial_basis_generation),
            reembed_chunk_size: AtomicUsize::new(DEFAULT_REEMBED_CHUNK_SIZE),
            batch_embed_nanos: AtomicU64::new(0),
            batch_write_nanos: AtomicU64::new(0),
            training_path_decisions: Mutex::new(BTreeMap::new()),
        };
        // Rehydrate the base snapshot plus crash-durable reference deltas.
        engine.reload_counts_from_storage()?;
        Ok(engine)
    }
}
