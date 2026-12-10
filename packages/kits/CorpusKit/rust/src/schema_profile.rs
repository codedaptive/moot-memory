// schema_profile.rs: the module index of the operating-profile schema declarations and configuration validation.
//! Explicit operating-profile schema declarations, and operating-mode and index-unit-policy
//! validation.
//!
//! STANDALONE — CorpusKit owns canonical documents (`corpus_documents` +
//! change journal), the derived tables, `corpus_index_state`, and — only
//! when passage indexing is enabled — `corpus_passages` (token-budgeted
//! UTF-8 RANGES; no verbatim text).
//!
//! ATTACHED — LocusKit Drawers are canonical; the declaration carries
//! ONLY rebuildable derived state keyed by canonical content ID:
//! iix_termfreqs + iix_doclens, corpus_provider_basis +
//! corpus_provider_counts, and corpus_index_state. It EXCLUDES chunks,
//! corpus_metadata, corpus_documents, corpus_passages, removed_sources
//! corpus_erasures and corpus_sync_engine_state.
//!
//! Both profiles declare the iix_* tables in the estate storage, where
//! `InvertedIndexStore` reads and writes them in both ports, so each port
//! opens the other's fixtures.

mod attached_declaration;
mod attached_excluded_tables;
mod corpus_content_configuration;
mod corpus_index_unit_policy;
mod corpus_operating_mode;
mod inverted_index_declaration;
#[cfg(feature = "standalone-passages")]
mod passages_table;
mod profile_version;
mod standalone_declaration;

pub use attached_declaration::attached_declaration;
pub use attached_excluded_tables::attached_excluded_tables;
pub use corpus_content_configuration::CorpusContentConfiguration;
pub use corpus_index_unit_policy::CorpusIndexUnitPolicy;
pub use corpus_operating_mode::CorpusOperatingMode;
pub use inverted_index_declaration::inverted_index_declaration;
#[cfg(feature = "standalone-passages")]
pub use passages_table::passages_table;
use profile_version::profile_version;
pub use standalone_declaration::standalone_declaration;
