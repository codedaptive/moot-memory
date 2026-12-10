// engine_open.rs: `CorpusContentEngine` the constructors: `scoped_lsa_resources`, `open`, `open_readonly`, `standalone_on`, `standalone_on_with_policy`.

use super::*;

impl CorpusContentEngine {
    /// Share the engine's existing stores/source with scoped LSA production.
    pub fn scoped_lsa_resources(&self) -> (Arc<dyn Storage>, Arc<VectorStore>, Arc<dyn CorpusContentSource>) {
        (Arc::clone(&self.storage), Arc::clone(&self.vector_store), Arc::clone(&self.source))
    }

    /// Construct the engine over a validated configuration and content
    /// source. In attached mode NO canonical content table is created.
    pub fn open(
        storage: Arc<dyn Storage>,
        configuration: CorpusContentConfiguration,
        source: Arc<dyn CorpusContentSource>,
        models: Vec<EmbeddingModelConfig>,
    ) -> CorpusKitResult<Self> {
        Self::open_with_policy(storage, configuration, source, models, false)
    }

    /// Open existing compatible derived stores without migrations or policy writes.
    /// The corpus profile, vector store and representation-claims declarations are
    /// registered on `storage` through `open_existing`; a ledger version behind or
    /// ahead of the declaration, or a missing or mismatched table, fails with
    /// `StoreUnavailable` (open writable to upgrade first).
    /// Query providers and persisted counts are rehydrated normally. Callers must
    /// also refrain from invoking mutation/reconciliation operations on this engine.
    pub fn open_readonly(
        storage: Arc<dyn Storage>,
        configuration: CorpusContentConfiguration,
        source: Arc<dyn CorpusContentSource>,
        models: Vec<EmbeddingModelConfig>,
    ) -> CorpusKitResult<Self> {
        Self::open_with_policy(storage, configuration, source, models, true)
    }

    /// STANDALONE convenience: construct a whole-content standalone engine
    /// that OWNS its canonical documents (a `CorpusDocumentStore` over the
    /// same storage).
    pub fn standalone_on(
        storage: Arc<dyn Storage>,
        models: Vec<EmbeddingModelConfig>,
    ) -> CorpusKitResult<Self> {
        storage
            .migrate(&CorpusDocumentStore::schema_declaration())
            .map_err(|e| CorpusKitError::StoreUnavailable(format!("{e:?}")))?;
        let store = Arc::new(CorpusDocumentStore::new(Arc::clone(&storage)));
        Self::open(
            storage,
            CorpusContentConfiguration::new(
                CorpusOperatingMode::Standalone,
                CorpusIndexUnitPolicy::WholeContent,
            )?,
            store as Arc<dyn CorpusContentSource>,
            models,
        )
    }

    /// Standalone SDK convenience with an explicit database-bound token-window
    /// policy. Absent from GLK/MOOTx01 builds.
    #[cfg(feature = "standalone-passages")]
    pub fn standalone_on_with_policy(
        storage: Arc<dyn Storage>,
        index_unit: CorpusIndexUnitPolicy,
        models: Vec<EmbeddingModelConfig>,
    ) -> CorpusKitResult<Self> {
        storage
            .migrate(&CorpusDocumentStore::schema_declaration())
            .map_err(|e| CorpusKitError::StoreUnavailable(format!("{e:?}")))?;
        let store = Arc::new(CorpusDocumentStore::new(Arc::clone(&storage)));
        Self::open(
            storage,
            CorpusContentConfiguration::new(CorpusOperatingMode::Standalone, index_unit)?,
            store as Arc<dyn CorpusContentSource>,
            models,
        )
    }
}
