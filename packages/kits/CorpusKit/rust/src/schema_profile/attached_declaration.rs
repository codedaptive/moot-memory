// attached_declaration.rs: `attached_declaration`, the attached profile declaration.

use super::{inverted_index_declaration, profile_version};
use crate::basis_store::BasisStore;
use crate::corpus_provider_counts_store::CorpusProviderCountsStore;
use crate::index_state_store::CorpusIndexStateStore;
use persistence_kit::SchemaDeclaration;

/// The attached profile declaration: ONLY rebuildable derived state keyed
/// by the canonical content ID. No canonical content table of any kind.
pub fn attached_declaration() -> SchemaDeclaration {
    let index_state = CorpusIndexStateStore::schema_declaration();
    let coverage =
        crate::provider_coverage_store::CorpusProviderCoverageStore::schema_declaration();
    let configuration =
        crate::provider_configuration_store::CorpusProviderConfigurationStore::schema_declaration();
    let iix = inverted_index_declaration();
    let basis = BasisStore::schema_declaration();
    let counts = CorpusProviderCountsStore::schema_declaration();

    let version = profile_version(&[
        &index_state,
        &coverage,
        &configuration,
        &iix,
        &basis,
        &counts,
    ]);
    let mut tables = Vec::new();
    tables.extend(index_state.tables.clone());
    tables.extend(coverage.tables.clone());
    tables.extend(configuration.tables.clone());
    tables.extend(iix.tables.clone());
    tables.extend(basis.tables.clone());
    tables.extend(counts.tables.clone());
    let mut indices = Vec::new();
    indices.extend(index_state.indices.clone());
    indices.extend(iix.indices.clone());
    SchemaDeclaration {
        kit_id: "CorpusKitAttached".to_string(),
        version,
        tables,
        indices,
        migrations: vec![],
    }
}
