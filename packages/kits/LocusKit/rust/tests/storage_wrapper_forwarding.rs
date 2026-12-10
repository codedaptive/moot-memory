//! The two inbound wrappers, `InboundSyncStorage` and `SensitivityFilteredStorage`,
//! forward the `Storage` methods whose trait default would otherwise answer for
//! the base: `merge_shard`, `table_exists`, `schema_ledger_version_for`,
//! `open_existing`, `with_bulk_writes`, `with_bulk_writes_options`,
//! `with_deferred_checkpoints`, `with_indices_dropped`, `audit_table_exists`,
//! `encryption_pending`, `has_no_tables` and `checkpoint_wal`.
//! A shard merge through either wrapper over a SQLite
//! estate copies the shard's rows, and every forwarded call reaches the base
//! (`Recording`); without the forward the trait default returns `FeatureGated`
//! for a merge, a table probe, a ledger probe, a read-only open and the
//! no-tables fact and the audit-table fact, runs a bracket's block without the
//! base's checkpoint policy or index-drop window, drops bulk-write options,
//! reports `false` for an estate whose encryption is pending, and answers
//! `WalCheckpointResult::NO_WAL` for a WAL checkpoint.
//!
//! The tests live under `storage_wrapper_forwarding/`, one file per forwarded
//! method group; `support.rs` holds the `Recording` double and the `wrappers`
//! helper they share.

mod support;
mod merge_shard;
mod forwarded_calls;
mod brackets;
mod audit_and_checkpoint;
mod encryption_pending;
mod has_no_tables;
