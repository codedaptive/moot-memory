// The integration-group test program for the crate (run with GROUP=integration):
// tests that open real SQLite/PostgreSQL stores and check query plans,
// bytecode, or schema upgrades, and checks that scan the crate's real source tree.
// Every file in this directory is a module of this program instead of its own
// executable, so a change relinks one program, not one per file. Run one file's
// tests with a name filter: `CARGO_TEST_ARGS="--test integration <module>::"`.
// A new test file is added here as `mod <file>;`; autotests is off in the
// manifest, so a file that is not listed does not run.
//
// `scratch` stays in tests/scratch.rs, because src/lib.rs and the unit and
// validation programs include it too; `store_impls_define_trait_defaults_support`
// stays in tests/ because the unit program declares it too. Both are included from
// tests/ through `#[path]`. `debt_index_fixture` is shared with the validation
// program, which includes it through `#[path]`.

#[path = "../scratch.rs"]
mod scratch;
#[path = "../store_impls_define_trait_defaults_support.rs"]
mod store_impls_define_trait_defaults_support;

mod audit_single_clock_tests;
mod clock_exhausted_refusal_tests;
mod debt_index_fixture;
mod debt_index_tests;
mod draw_audit_stamp_integration_tests;
mod expunge_ledgers_stored_spelling_tests;
mod gate_refusal_carried_out_tests;
mod gate_refusal_fixture;
mod kg_fact_vector_holder_index_tests;
mod lax_access_backfill_clock_refusal_tests;
mod lax_access_fixture;
mod live_storage_fixture;
mod model_registry_active_bit_tests;
mod model_registry_rows;
mod node_row_counts_tests;
mod rebin_audit_clock_tests;
mod registry_active_bit_tests;
mod regrade_clock_fixture;
mod seam_backfill_clock_refusal_tests;
mod source_transaction_now;
mod source_transaction_now_fixture;
mod store_impls_define_trait_defaults;
mod v24_index_drop;
mod v25_snapshot_hlc_columns;
mod v25_snapshot_hlc_fixture;
