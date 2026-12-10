// The integration-group test program for this crate (decision 281): tests on
// real files, real processes, the real commit worker and, for the live migration
// cases, a PostgreSQL server (they skip without one). Run with
// GROUP=integration; the unit run does
// not build it (`test = false` in the manifest). Add each file here as
// `mod <file>;`; autotests is off, so a file that is not listed does not run.
// `support` is the program's one setup module: the fixtures its test files share.

mod support;

mod batch_float_resident_tests;
mod get_payload_serving_generation_tests;
mod racing_write_recovery_tests;
mod shadow_mutation_worker_tests;
mod sidecar_temp_tests;
mod vector_store_postgres_live_migration_tests;
mod vectors_for_item_serving_generation_tests;
mod worker_deferred_window_tests;
