// standalone_declaration.rs: `standalone_declaration`, the standalone profile declaration.

#[cfg(feature = "standalone-passages")]
use super::passages_table;
use super::{inverted_index_declaration, profile_version};
use crate::basis_store::BasisStore;
use crate::corpus_provider_counts_store::CorpusProviderCountsStore;
use crate::document_store::CorpusDocumentStore;
use crate::index_state_store::CorpusIndexStateStore;
#[cfg(feature = "standalone-passages")]
use persistence_kit::IndexDeclaration;
use persistence_kit::SchemaDeclaration;

/// The standalone profile declaration.
pub fn standalone_declaration(passage_indexing: bool) -> SchemaDeclaration {
    #[cfg(not(feature = "standalone-passages"))]
    assert!(
        !passage_indexing,
        "standalone passage indexing is not compiled in this build"
    );
    let sync_state = crate::sync_engine_state_store::CorpusSyncEngineStateStore::schema_declaration();
    let documents = CorpusDocumentStore::schema_declaration();
    let index_state = CorpusIndexStateStore::schema_declaration();
    let coverage =
        crate::provider_coverage_store::CorpusProviderCoverageStore::schema_declaration();
    let configuration =
        crate::provider_configuration_store::CorpusProviderConfigurationStore::schema_declaration();
    let iix = inverted_index_declaration();
    let basis = BasisStore::schema_declaration();
    let counts = CorpusProviderCountsStore::schema_declaration();
    #[cfg(feature = "standalone-passages")]
    let index_configuration =
        crate::index_configuration_store::CorpusIndexConfigurationStore::schema_declaration();

    #[allow(unused_mut)] // mutable only in the standalone-passages build
    let mut components = vec![
        &sync_state,
        &documents,
        &index_state,
        &coverage,
        &configuration,
        &iix,
        &basis,
        &counts,
    ];
    #[cfg(feature = "standalone-passages")]
    components.push(&index_configuration);
    let version = profile_version(&components);
    let mut tables = Vec::new();
    tables.extend(sync_state.tables.clone());
    tables.extend(documents.tables.clone());
    tables.extend(index_state.tables.clone());
    tables.extend(coverage.tables.clone());
    tables.extend(configuration.tables.clone());
    tables.extend(iix.tables.clone());
    tables.extend(basis.tables.clone());
    tables.extend(counts.tables.clone());
    #[cfg(feature = "standalone-passages")]
    tables.extend(index_configuration.tables.clone());
    let mut indices = Vec::new();
    indices.extend(documents.indices.clone());
    indices.extend(index_state.indices.clone());
    indices.extend(iix.indices.clone());
    #[cfg(feature = "standalone-passages")]
    if passage_indexing {
        tables.push(passages_table());
        indices.push(IndexDeclaration::new(
            "idx_corpus_passages_content",
            "corpus_passages",
            vec!["content_id".to_string()],
        ));
    }
    SchemaDeclaration {
        kit_id: "CorpusKitStandalone".to_string(),
        version,
        tables,
        indices,
        migrations: vec![],
    }
}
