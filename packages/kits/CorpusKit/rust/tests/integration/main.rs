// The integration group joins real storage, indexing and recall units.
// The unit program's serial locks; this program uses only `shared_lock`.
#[path = "../serial/mod.rs"]
#[allow(dead_code)]
mod serial;
// The unit program's scratch directories and shared-rows-retained index helpers.
#[path = "../scratch/mod.rs"]
mod scratch;
#[path = "../shared_rows_retained_index/mod.rs"]
mod shared_rows_retained_index;
// The unit program's drain-timestamp instants, texts and record helpers.
#[path = "../drain_time/mod.rs"]
mod drain_time;
// The unit program's dense-text recording provider, record source and engine opener.
#[path = "../dense_text/mod.rs"]
mod dense_text;
// The unit program's sync engine state fixtures: estate, trainable spy models and erasure helpers.
#[path = "../sync_engine_state_tests/fixtures.rs"]
#[allow(dead_code)]
mod sync_engine_state_fixtures;

mod basis_format_gate_sqlite_tests;
mod basis_publication_busy_tests;
mod bundle_store_shared_vector_tests;
mod content_drain_claim_limit_tests;
mod content_engine_lane1_reconcile_tests;
mod corpus_on_encoded_drain_clock_tests;
mod lane_one_writer_sqlite_tests;
mod killed_retrain_basis_tests;
mod reindex_basis_publish_seam_tests;
mod reindex_pass_gate_tests;
mod settle_gate_recheck_tests;
mod train_settle_gate_tests;
// The one setup module of this program: the reindex-basis Fixture and the young-slot engines the settle and gate tests share.
mod setup;
mod settle_young_slots_only_tests;
mod settle_uncovered_slot_tests;
mod first_ingest_gate_tests;
mod corpus_erasure_phase_b_tests;
mod dense_text_drain_tests;
mod drain_clock_on_encoded_tests;
mod drain_release_tests;
mod maximum_limit_recall_tests;
#[cfg(feature = "standalone-passages")]
mod passage_young_basis_settle_tests;
mod shared_rows_retained_index_tests;
mod sync_engine_state_erasure_generation_tests;
