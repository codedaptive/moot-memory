//! The VectorStore v5 → v7 ladder on a live PostgreSQL server. SQLite recreates
//! `vectors` to widen its UNIQUE constraint; PostgreSQL alters the table in place
//! through the v5 → v6 hop's `Custom { postgresql }` statements: add `generation`,
//! drop the v5 constraint, install UNIQUE(item_id, vector_index, model_id, generation).
//!
//! Integration group (decision 281): each case needs a live server and the
//! `psql` client on PATH. The unit file tests/vector_store_postgres_migration_tests.rs
//! keeps the pin of the hop's PostgreSQL text. Twin:
//! Tests/Integration/SynapseKitIntegrationTests/VectorStorePostgreSQLLiveMigrationTests.swift.
//!
//! The cases run only when `PERSISTENCEKIT_PG_URL` names a server (the root
//! Makefile exports it after `make pg-up`). The gate is PersistenceKit's
//! `pg_test_support::pg_base_url`: unset or empty, each case prints a skip line
//! and passes, so only a live log proves they ran, unless
//! `POSTGRES_TEST_REQUIRED=1`, which makes a missing server a failure, as the
//! Swift suite's trait does. Each creates a throwaway database through `psql`
//! (one PostgreSQL database is one estate, so a v5 fixture needs a database no
//! other test has opened) and drops it with `WITH (FORCE)` on every path.
//!
//! The v5 fixture is opened through the v5 declaration in
//! tests/integration/support/postgres_live.rs (the vectors and hnsw_graph
//! tables, indices and ladder as schema v5 shipped them), so the PostgreSQL
//! DDL, constraint name included, is exactly what a v5 estate holds. That file
//! holds the setup (fixture, catalog query and psql helpers); this one holds
//! the cases.

use crate::support::postgres_live::{catalog, storage, v5_declaration, v5_row, FreshDatabase};
use persistence_kit::pg_test_support::pg_base_url;
use persistence_kit::{Storage, StorageError, TypedValue};
use synapsekit::VectorStore;
use uuid::Uuid;

/// The catalog facts the v6+ schema must show on PostgreSQL, whether the estate
/// was migrated from v5 or created fresh. The Swift suite expects the same list.
const EXPECTED_CATALOG: [&str; 10] = [
    "column hnsw_graph.generation bigint NO 0",
    "column vectors.generation bigint NO 0",
    "index idx_vectors_filed_at_item",
    "index idx_vectors_item",
    "index idx_vectors_item_model_kind_generation",
    "index idx_vectors_model_generation",
    "index idx_vectors_model_item",
    "table vector_generations",
    "unique vectors_item_id_vector_index_model_id_generation_key UNIQUE (item_id, vector_index, model_id, generation)",
    "version 7",
];

#[test]
fn live_v5_estate_migrates_to_the_declared_schema() {
    let Some(admin) = pg_base_url("live_v5_estate_migrates_to_the_declared_schema") else {
        return;
    };
    let db = FreshDatabase::new(&admin);
    let item_id = format!("item-{}", Uuid::new_v4());
    let row_id = Uuid::new_v4();

    // A v5 estate holding one vector row.
    {
        let storage = storage(&db.url);
        storage.open(&v5_declaration()).expect("open the v5 estate");
        storage
            .row_store()
            .insert("vectors", v5_row(row_id, &item_id))
            .expect("insert a v5 row");
        storage.close().expect("close the v5 estate");
    }

    // Reopen at the declared schema: the ladder runs 5 -> 6 -> 7.
    let storage = storage(&db.url);
    storage
        .open(&VectorStore::schema_declaration())
        .expect("open the v5 estate at the declared schema");
    let rows = storage
        .row_store()
        .query("vectors", None, &[], None, None)
        .expect("query vectors");

    // The v5 row survives as a serving-generation (0) row.
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].get("id"), Some(&TypedValue::Uuid(row_id)));
    assert_eq!(rows[0].get("generation"), Some(&TypedValue::Int(0)));

    // The wider constraint admits a shadow row for the same position and
    // refuses a second row at the same generation.
    let mut shadow = v5_row(Uuid::new_v4(), &item_id);
    shadow.insert("generation".into(), TypedValue::Int(1));
    storage
        .row_store()
        .insert("vectors", shadow)
        .expect("a generation-1 row beside the generation-0 row");
    let mut duplicate = v5_row(Uuid::new_v4(), &item_id);
    duplicate.insert("generation".into(), TypedValue::Int(1));
    let refused = storage.row_store().insert("vectors", duplicate);
    assert!(
        matches!(refused, Err(StorageError::DuplicateKey { .. })),
        "a second generation-1 row is refused, got {refused:?}"
    );
    storage.close().expect("close the migrated estate");

    assert_eq!(catalog(&db.url), EXPECTED_CATALOG);
}

#[test]
fn live_fresh_estate_ends_with_the_same_catalog() {
    let Some(admin) = pg_base_url("live_fresh_estate_ends_with_the_same_catalog") else {
        return;
    };
    let db = FreshDatabase::new(&admin);
    let storage = storage(&db.url);
    storage
        .open(&VectorStore::schema_declaration())
        .expect("open a fresh estate at the declared schema");
    storage.close().expect("close the fresh estate");

    assert_eq!(catalog(&db.url), EXPECTED_CATALOG);
}
