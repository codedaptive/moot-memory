//! `VectorStore::prepare_schema_ledger` and
//! `VectorRepresentationClaims::prepare_schema_ledger` move the vector tier's
//! schema-version ledger rows from their former kit ids (VectorKit /
//! VectorKitClaims) to the current ids before the ladder runs.
//!
//! Tests:
//!   1. The constants: the current id is the declared kit id and the former
//!      ids are the pinned rename pair.
//!   2. Fresh storage: no row under either id, prepare is a no-op and creates
//!      nothing.
//!   3. Legacy row: a `VectorKit` v6 row moves to `SynapseKit` at v6 and the
//!      old id has no row; the claims ledger does the same for v1.
//!   4. Rows under both ids (the generation-3 SQLite fixture of §5 plus a
//!      `SynapseKit` row at the current declaration version): prepare
//!      returns `Ok`, both rows stay with their
//!      versions, and prepare + migrate keeps the row at generation 3. The
//!      claims ledger likewise passes with both its rows left in place.
//!   5. SQLite estate a pre-rename runtime left behind (ledger row `VectorKit`
//!      at the current declaration version, one `vectors` row at generation
//!      3): prepare + migrate keeps the
//!      row at generation 3 and the ledger carries one row, under `SynapseKit`.
//!      Control: migrate without prepare replays the ladder and folds the
//!      generation to 0 (the failure the preparation exists to prevent).

mod ledger_rename;
mod sqlite_generation;

use persistence_kit::inmemory::InMemoryStorage;
use persistence_kit::{
    BackendConfiguration, EstateConfiguration, SchemaDeclaration, SqliteStorage, Storage,
    TypedValue,
};
use std::collections::BTreeMap;
use std::sync::Arc;
use synapsekit::{VectorRepresentationClaims, VectorStore};
use uuid::Uuid;

const NOW: i64 = 1_756_000_000_000;

/// Record a schema-version ledger row for `kit_id` at `version` without
/// declaring any table: the row a store leaves behind when it opens an estate.
fn seed_ledger(storage: &dyn Storage, kit_id: &str, version: i32) {
    storage
        .migrate(&SchemaDeclaration::new(kit_id, version, vec![]))
        .expect("seed ledger row");
}

fn version(storage: &dyn Storage, kit_id: &str) -> i32 {
    storage
        .current_schema_version_for(kit_id)
        .expect("ledger version")
}

fn in_memory() -> Arc<dyn Storage> {
    Arc::new(InMemoryStorage::new(EstateConfiguration::new(
        Uuid::new_v4(),
        BackendConfiguration::InMemory,
    )))
}

// §5 SQLite: the ladder does not replay after preparation

#[derive(Debug, PartialEq, Eq)]
struct VectorState {
    rows: usize,
    generation: i64,
    new_version: i32,
    old_version: i32,
}

/// Build a SQLite estate a pre-rename runtime left behind: the vector tables
/// at their current layout under the OLD ledger id, one `vectors` row at
/// generation 3. With `seed_current_id_row` a ledger row under the NEW id at
/// the current version is added as well (the conflicted ledger). Then
/// (optionally) prepare the ledger, apply the current declaration, and report
/// the row count, that row's generation, and the ledger versions under the
/// NEW and the OLD id.
fn sqlite_vector_state_after_migrate(prepare_first: bool, seed_current_id_row: bool) -> VectorState {
    // Dropped when this function returns or unwinds, removing the estate
    // database and its -wal / -shm files.
    let scratch = tempfile::Builder::new().prefix("synapsekit-ledger-").tempdir().expect("create scratch dir");
    let path = scratch.path().join("estate.sqlite").to_string_lossy().into_owned();
    let storage: Arc<dyn Storage> = Arc::new(
        SqliteStorage::new(EstateConfiguration::new(
            Uuid::new_v4(),
            BackendConfiguration::Sqlite {
                path,
                busy_timeout_secs: 5.0,
            },
        ))
        .expect("open sqlite"),
    );

    let current = VectorStore::schema_declaration();
    let legacy = SchemaDeclaration {
        kit_id: VectorStore::FORMER_KIT_IDS[0].to_string(),
        ..current.clone()
    };
    storage.migrate(&legacy).expect("legacy vector schema");
    let mut row: BTreeMap<String, TypedValue> = BTreeMap::new();
    row.insert("id".into(), TypedValue::Uuid(Uuid::new_v4()));
    row.insert("item_id".into(), TypedValue::Text("item-1".into()));
    row.insert("vector_index".into(), TypedValue::Int(0));
    row.insert("model_id".into(), TypedValue::Text("model-1".into()));
    row.insert("model_version".into(), TypedValue::Text("1".into()));
    row.insert("kind".into(), TypedValue::Int(0));
    row.insert("dim".into(), TypedValue::Int(256));
    row.insert("payload".into(), TypedValue::Blob(vec![0xA5; 32]));
    row.insert("scale".into(), TypedValue::Null);
    row.insert("filed_at".into(), TypedValue::Timestamp(NOW));
    row.insert("ext".into(), TypedValue::Null);
    row.insert("generation".into(), TypedValue::Int(3));
    storage
        .row_store()
        .insert("vectors", row)
        .expect("insert vector row");

    if seed_current_id_row {
        seed_ledger(storage.as_ref(), VectorStore::KIT_ID, current.version);
    }
    if prepare_first {
        VectorStore::prepare_schema_ledger(storage.as_ref()).expect("prepare");
    }
    storage.migrate(&current).expect("current vector schema");
    let vectors = storage
        .row_store()
        .query("vectors", None, &[], None, None)
        .expect("query vectors");
    let generation = match vectors.first().and_then(|r| r.get("generation")) {
        Some(TypedValue::Int(v)) => *v,
        _ => -1,
    };
    let state = VectorState {
        rows: vectors.len(),
        generation,
        new_version: version(storage.as_ref(), VectorStore::KIT_ID),
        old_version: version(storage.as_ref(), VectorStore::FORMER_KIT_IDS[0]),
    };
    storage.close().expect("close");
    state
}
