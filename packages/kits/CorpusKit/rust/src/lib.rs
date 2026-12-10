// The crate index (mod lines and re-exports): it stays whole past 150 lines under the small-files conversion.
//! corpus-kit: the RAG layer of the GeniusLocus substrate.
//!
//! Depends on synapsekit (vector primitives), persistence-kit (content and
//! bundle persistence), convergence-kit (replication), engram-lib (the Engram
//! type) and substrate-lib (HLC, fingerprints).
//!
//! This crate ships the traits, primitives and persistence-backed engines.
//! Concrete tokenizers, including the `DeterministicTokenizer` test stub, and
//! concrete embedding providers live in the sibling `corpus-kit-providers`
//! crate. Concrete embedding providers conform to `synapsekit::EmbeddingProvider`
//! directly. The providers crate ships the implementations that imply a model
//! bundle or a documented test stub.
//!
//! Module layout: `corpus` is the 1.0 compatibility entry point (`Corpus`,
//! `EmbeddingModelConfig`); `content_engine` and `content_engine_queue` are the
//! canonical-content engine; `engine`, `encoder` and `corpus` hold the lexical,
//! encoder and float-lane subsystems.
// The five-byte blob frame (magic + format version) that core checks at open
// to recognise a blob written by another codec generation.
pub mod basis_blob_frame;
pub mod basis_store;
pub mod bm25_index;
pub mod bundle_store;
pub(crate) mod candidate_window;
pub mod chunk;
pub mod chunker;
// Canonical content boundary and operating profiles.
pub mod content;
pub mod content_engine;
pub mod ssc_facts;
pub mod content_engine_queue;
mod carried_claim_limit;
mod content_drain_claim_limit;
#[cfg(any(feature = "test-seams", feature = "canonical-test-seams"))]
mod with_content_drain_claim_limit_on_this_thread;
#[cfg(any(feature = "test-seams", feature = "canonical-test-seams"))]
pub use with_content_drain_claim_limit_on_this_thread::with_content_drain_claim_limit_on_this_thread;
pub mod corpus;
pub mod corpus_content_engine_mode;
pub mod corpus_ingest_queue;
pub mod corpus_provider_counts_store;
mod persisted_counts_reference_flags;
mod counts_upgrade;
pub use counts_upgrade::{CorpusCountsUpgradeAction, CorpusCountsUpgradeClassification, CorpusCountsUpgradeObservation, CorpusCountsUpgradeReason, CorpusCountsUpgradeReport};
pub mod document_store;
pub mod encoder;
pub mod engine;
pub mod error;
// The standalone erasure fact (`corpus_erasures`) and the inbound sync seam that applies it.
pub mod erasure_store;
mod estate_clock;
pub mod hybrid_recall;
pub mod inbound_sync_storage;
pub mod index_state_operational;
pub mod index_state_store;
#[cfg(feature = "standalone-passages")]
pub mod index_configuration_store;
pub mod provider_configuration_store;
pub mod provider_coverage_store;
pub mod reindex_latch;
pub mod removed_source_store;
pub mod schema_profile;
mod send_hlc;
mod store_unavailable;
pub mod scoped_signal_identity;
pub mod arctic_span_reader;
pub use arctic_span_reader::ArcticSpanReader;
pub mod scoped_centroids;
pub use scoped_centroids::{CentroidContribution, ContainerCentroid, ContainerCentroidError, ContainerCentroidFold, IncrementalCentroid, SourceSetDigest};
pub use scoped_signal_identity::{ProviderScope, ProviderScopeKind, ScopedModelID, SignalSpace};
pub mod sub_span_scoring;
pub mod sync_manifest;
pub mod sync_engine_state_store;
pub use sync_engine_state_store::{CorpusSyncEngineKind, CorpusSyncEngineInitializationState, CorpusSyncEngineStateStore};
pub mod tokenizer;
// Type-erasure seam for trainable embedding bases. Declared in core so the
// providers crate can implement it without core depending on it: providers
// depend on core, never the reverse.
pub mod trainable_embedding_basis;

pub use basis_store::{BasisStore, PersistedBasis};
pub use bm25_index::*;
pub use bundle_store::*;
pub use chunk::*;
pub use chunker::*;
pub use content::{
    content_digest, CorpusContentChange, CorpusContentChangeBatch, CorpusContentId,
    CorpusContentRecord, CorpusContentSource, CorpusContentStore,
};
pub use content_engine::{
    content_id_from_item_key, lexical_index_text, ContentIndexJob, ContentIndexJobKind,
    CorpusContentEngine, CorpusContentHit, CorpusEvidence, KeywordReindexReport, CLAIMS_CONSUMER,
    CONTENT_ENGINE_INDEX_VERSION,
};
#[cfg(feature = "standalone-passages")]
pub use content_engine::passage_ranges;
#[cfg(feature = "standalone-passages")]
pub use index_configuration_store::CorpusIndexConfigurationStore;
pub use corpus::Corpus;
pub use corpus::{CorpusRetrainingProgress, CorpusRetrainingReport, RetrainingPhase};
pub use corpus::CorpusPathReason;
pub use corpus::EmbeddingModelConfig;
pub use corpus::FloatDiscriminationSignal;
pub use corpus::FloatLaneOutcome;
pub use corpus::TrainingPathDecision;
pub use corpus_content_engine_mode::CorpusContentEngineMode;
pub use document_store::CorpusDocumentStore;
pub use erasure_store::{erasure_uuid, CorpusErasureStore};
pub use inbound_sync_storage::CorpusInboundSyncStorage;
pub use encoder::{
    CrossEncoderEffort, CrossEncoderProfile, EncoderError, EncoderModelSpec, PairScorer, RerankAction, RerankDirective,
    SpanEncoder,
};
pub use index_state_store::{CorpusIndexState, CorpusIndexStateStore};
pub use schema_profile::{
    attached_declaration, attached_excluded_tables, standalone_declaration,
    CorpusContentConfiguration, CorpusIndexUnitPolicy, CorpusOperatingMode,
};
// Sparse retrieval and fusion types.
pub use engine::{FusedHit, ImpactPosting, LaneTag, SparseHit};
// Inverted index, BM25 weighting and persistence store types.
pub use engine::{
    quantize_impact, Algorithm, BM25Parameters, BM25Weighting, InvertedIndex, InvertedIndexStore,
    TermFreqTable, BLOCK_SIZE, QUANT_SCALE,
};
// Generalized RRF fusion entry points.
pub use engine::{fuse, fuse_scored};
pub use error::*;
pub use hybrid_recall::*;
// Sub-span max-cosine scoring primitives, re-exported so callers need not
// name the module path.
pub use sub_span_scoring::{
    capped_text, cosine_similarity, score as score_sub_spans_raw, sub_span_ranges, SubSpanBudget,
    SubSpanScoringOutcome, DEFAULT_OVERLAP_TOKENS, DEFAULT_WINDOW_TOKENS,
};
pub use sync_manifest::*;
pub use tokenizer::*;
pub use trainable_embedding_basis::TrainableEmbeddingBasis;
pub use trainable_embedding_basis::{RetrainingBudget, RetrainingOutcome, RetrainingSkipReason};


/// The integration tests' scratch-directory guard, shared with the unit tests.
#[cfg(test)]
#[path = "../tests/scratch/mod.rs"]
pub(crate) mod test_scratch;

/// Every schema declaration this crate ships has a migration ladder that ends
/// exactly at its declared version (PERSISTENCEKIT_SPEC I-7,
/// `SchemaDeclaration::ladder_ends_at_declared_version`). A ladder that stopped
/// below would let the runner stamp the declared version past operations that
/// never ran. A new declaration joins this list.
#[cfg(test)]
mod ladder_end_tests;
