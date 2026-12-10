//! Subject trio tests.
//!
//! The subject is the one-sentence AI-facing summary of a drawer's
//! content — three nullable columns (`subject`, `subject_pipeline_version`,
//! `subject_at`) written or cleared together. NULL `subject` is the
//! backfill-eligibility predicate; there is no presence bit (the
//! operational feature-flag region is full) and no bool field. Every
//! content-touching write NULLs the trio in the same statement, exactly
//! as it NULLs `ssc_facts`.
//!
//! Most tests use `InMemoryDrawerStore`. It wraps `DrawerStoreCore`, which
//! holds the real `set_subject_representation` / `count_missing_subject` /
//! expunge logic; the SQLite and Postgres stores wrap that same core. The
//! NULL-version debt tests run the count on SQLite and on InMemory.
//!
//! The tests live under `subject_representation_tests/`; the shared fixtures are in `support.rs`.

mod support;
mod entity_and_store_round_trip;
mod grapheme_contract;
mod expunge_scrub;
mod count_missing_subject;
mod tier_aware_debt;
mod custody_audit;
