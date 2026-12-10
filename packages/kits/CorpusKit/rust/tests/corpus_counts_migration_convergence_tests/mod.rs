// Counts migration convergence tests, one subject per child module (declared at the end of this file).
// Past 150 lines: the header and the setup corpus_counts_migration_convergence_tests's child test modules share; one file keeps the helpers they share.
//! corpus_counts_migration_convergence_tests — the v3 to v4 counts migration.
//!
//! Two scenarios:
//!
//!   A. **Migration CREATE-only invariant:** Opening a v3 estate with the
//!      v4 schema triggers the v3→v4 migration, which is CREATE-only. The legacy
//!      `corpus_provider_vocab` rows must be PRESENT immediately after the migration
//!      (the open path is bulk-transform-free) and ABSENT only after the explicit
//!      upgrade ops (DELETE vocab, UPDATE counts to empty blob, reindex latch).
//!      The `doc_count`/`vocab_size` anchors survive the blob zero; the reindex
//!      manifest key is set.
//!
//!   B. **Fresh v4 ↔ migrated v4 convergence:** A freshly opened v4 estate and a
//!      v3→v4-migrated estate both receive the same term payloads. `load_term_payloads`
//!      must return identical results, proving the two code paths share one
//!      read-layer.
//!
//! Uses file-backed SQLite (never InMemory): the migration ladder runs only
//! through SqliteStorage, so InMemory cannot exercise it.

use corpus_kit::corpus_provider_counts_store::{CorpusProviderCountsStore, PersistedCounts};
use corpus_kit::reindex_latch::{reindex_required, REINDEX_MANIFEST_KEY};
use persistence_kit::predicate::StoragePredicate;
use persistence_kit::schema::{ColumnDeclaration, SchemaDeclaration, TableDeclaration};
use persistence_kit::storage::{BackendConfiguration, EstateConfiguration, Storage};
use persistence_kit::sqlite::SqliteStorage;
use persistence_kit::types::{Column, TypedValue};
use queuekit::facade::QueueKit;
use queuekit::persistencekit::PersistenceKitBackend;
use persistence_kit::inmemory::InMemoryStorage;
use std::collections::BTreeMap;
use std::sync::Arc;
use uuid::Uuid;

use crate::scratch;
use scratch::ScratchDir;

// ─── Deterministic time constant ────────────────────────────────────────────

/// Epoch-milliseconds passed to reindex_required and stamped on counts rows. Never
/// SystemTime::now() (determinism mandate).
const NOW_MILLIS: i64 = 1_755_500_000_000;

// ─── Schema helpers ──────────────────────────────────────────────────────────

/// The `corpus_provider_counts` table declaration. Mirrors
/// `CorpusProviderCountsStore::schema_declaration`'s first table.
fn counts_table() -> TableDeclaration {
    TableDeclaration::new(
        "corpus_provider_counts",
        vec![
            ColumnDeclaration::text("model_id"),
            ColumnDeclaration::text("model_version"),
            ColumnDeclaration::blob("counts"),
            ColumnDeclaration::int("doc_count"),
            ColumnDeclaration::int("vocab_size"),
            ColumnDeclaration::timestamp("updated_at"),
            ColumnDeclaration::json("ext").nullable(),
        ],
        vec!["model_id".to_string(), "model_version".to_string()],
    )
}

/// The `corpus_provider_count_references` table declaration. Mirrors the second
/// table in `CorpusProviderCountsStore::schema_declaration`.
fn references_table() -> TableDeclaration {
    TableDeclaration::new(
        "corpus_provider_count_references",
        vec![
            ColumnDeclaration::text("model_id"),
            ColumnDeclaration::text("model_version"),
            ColumnDeclaration::text("content_id"),
            ColumnDeclaration::int("revision"),
            ColumnDeclaration::text("digest"),
            ColumnDeclaration::timestamp("updated_at"),
            ColumnDeclaration::json("ext").nullable(),
        ],
        vec![
            "model_id".to_string(),
            "model_version".to_string(),
            "content_id".to_string(),
        ],
    )
}

/// The v3 text-keyed vocab table. Created by the v2→v3 migration; superseded
/// by the v4 integer-keyed pair, but NOT dropped in the open path.
fn vocab_table() -> TableDeclaration {
    TableDeclaration::new(
        "corpus_provider_vocab",
        vec![
            ColumnDeclaration::text("model_id"),
            ColumnDeclaration::text("model_version"),
            ColumnDeclaration::text("term"),
            ColumnDeclaration::blob("vector"),
            ColumnDeclaration::json("ext").nullable(),
        ],
        vec![
            "model_id".to_string(),
            "model_version".to_string(),
            "term".to_string(),
        ],
    )
}

/// A v3 schema declaration: the three corpus tables.
///
/// Named "CorpusKitCounts" — the SAME name as `CorpusProviderCountsStore::
/// schema_declaration()` — so that when the v4 schema is subsequently opened on
/// the same file, the migration ladder detects the recorded version (3) and
/// applies the v3→v4 step (CREATE only, never DROP).
fn v3_schema() -> SchemaDeclaration {
    SchemaDeclaration::new(
        "CorpusKitCounts",
        3,
        vec![counts_table(), references_table(), vocab_table()],
    )
}

// ─── Storage helpers ─────────────────────────────────────────────────────────

/// A unique on-disk SQLite path inside a scratch directory. The directory,
/// with the file and its `-wal` / `-shm` siblings, goes when the guard drops.
fn scratch_path() -> (String, ScratchDir) {
    let scratch = ScratchDir::new("conv");
    (scratch.file("estate.sqlite3"), scratch)
}

/// Open a file-backed SQLite storage instance at `path`. Does NOT run any
/// migration — callers call `storage.migrate(schema)` explicitly.
fn open_storage(path: &str) -> Arc<dyn Storage> {
    let config = EstateConfiguration::new(
        Uuid::new_v4(),
        BackendConfiguration::Sqlite {
            path: path.to_string(),
            busy_timeout_secs: 5.0,
        },
    );
    Arc::new(SqliteStorage::new(config).expect("open sqlite"))
}

/// A deterministic 8-byte mock vector for a given term index. The real
/// providers use 8192-byte vectors (RI: 2048 × f32); 8 bytes is enough for
/// round-trip identity tests.
fn term_vector(seed: u8) -> Vec<u8> {
    vec![seed; 8]
}

/// A minimal key-value `manifest` schema, needed so `reindex_required` can write
/// the latch key. The real estate carries this table as part of the LocusKit
/// schema, and the latch's caller has that declaration open on the storage
/// (CorpusKit never declares another kit's table). The test stands in for
/// LocusKit with its own kit, migrated on the instance the latch writes through,
/// as the Swift twin `CorpusCountsMigrationConvergenceTests` does.
fn manifest_schema() -> SchemaDeclaration {
    SchemaDeclaration::new(
        "ManifestForConvergenceTest",
        1,
        vec![TableDeclaration::new(
            "manifest",
            vec![ColumnDeclaration::text("key"), ColumnDeclaration::text("value")],
            vec!["key".to_string()],
        )],
    )
}

/// An in-memory QueueKit backed by PersistenceKitBackend. The convergence tests
/// use in-memory queues — they test store-layer semantics, not queue durability.
fn in_memory_queue() -> QueueKit<PersistenceKitBackend> {
    let cfg = EstateConfiguration::new(Uuid::new_v4(), BackendConfiguration::InMemory);
    let st: Arc<dyn Storage> = Arc::new(InMemoryStorage::new(cfg));
    PersistenceKitBackend::open_schema(st.as_ref()).expect("open queue schema");
    let backend = PersistenceKitBackend::new(st);
    QueueKit::new(backend)
}

/// Read the reindex manifest latch value from the `manifest` table in
/// `storage`. Returns `Some("1")` when set, `None` when absent.
fn read_manifest_flag(storage: &dyn Storage) -> Option<String> {
    let key_col = Column::new("manifest", "key");
    let rows = storage
        .row_store()
        .query(
            "manifest",
            Some(&StoragePredicate::Eq(
                key_col,
                TypedValue::Text(REINDEX_MANIFEST_KEY.to_string()),
            )),
            &[],
            None,
            None,
        )
        .expect("query manifest");
    rows.into_iter().next().and_then(|row| {
        if let Some(TypedValue::Text(v)) = row.get("value") {
            Some(v.clone())
        } else {
            None
        }
    })
}

mod migration;
mod convergence;
