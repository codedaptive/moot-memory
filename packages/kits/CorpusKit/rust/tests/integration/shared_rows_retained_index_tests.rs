//! T2..T6 of the shared-rows-retained partial index: the cases that run on real
//! SQLite files. The index, its predicate and the shared constants and helpers are
//! described in `tests/shared_rows_retained_index/mod.rs`; T1, the pure layout
//! signature case, is in the unit program (`tests/shared_rows_retained_index_tests.rs`).

use corpus_kit::CorpusIndexStateStore;
use persistence_kit::TypedValue;
use std::collections::BTreeMap;
use std::sync::Arc;
use uuid::Uuid;

use crate::scratch;
use crate::shared_rows_retained_index::{
    checkpoint, index_entry, open_read_only, open_sqlite, populate_pre_index_estate, raw_rows,
    reopen_with_real_declaration, version_one_declaration, INDEX_NAME, KIT_ID, NOW, RETAINED_MASK,
    RETAINED_QUERY, WHERE_FRAGMENT,
};
use scratch::ScratchDir;

/// T2. Migrating a fresh SQLite file creates the partial index on the
/// checkpoint table, with the predicate in its DDL.
#[test]
fn migrate_fresh_sqlite_file_creates_shared_rows_retained_partial_index() {
    let scratch = ScratchDir::new("sharedrows-fresh");
    let path = scratch.file(&format!("ixstate-{}.sqlite3", Uuid::new_v4()));
    {
        let storage = open_sqlite(&path);
        storage
            .migrate(&CorpusIndexStateStore::schema_declaration())
            .expect("migrate fresh file");
    }
    let conn = open_read_only(&path);
    let entry = index_entry(&conn, INDEX_NAME);
    assert!(entry.is_some(), "sqlite_master has no index named {INDEX_NAME}");
    let (tbl_name, sql) = entry.expect("checked above");
    assert_eq!(tbl_name, "corpus_index_state", "index is on the wrong table");
    let sql = sql.unwrap_or_default();
    assert!(
        sql.contains(WHERE_FRAGMENT),
        "index DDL lacks the predicate {WHERE_FRAGMENT:?}; sql was: {sql}"
    );
}

/// T3. A populated estate at version 4 that was created without the index
/// gains it on reopen. The four existing rows are unchanged and the kit's
/// stored version is still 4.
#[test]
fn migrate_populated_estate_adds_index_and_keeps_rows_and_version() {
    let scratch = ScratchDir::new("sharedrows-populated");
    let path = scratch.file(&format!("ixstate-{}.sqlite3", Uuid::new_v4()));
    populate_pre_index_estate(&path);
    let before = raw_rows(&open_read_only(&path));
    assert_eq!(before.len(), 4, "pre-index estate should hold four rows");

    {
        let storage = open_sqlite(&path);
        storage
            .migrate(&CorpusIndexStateStore::schema_declaration())
            .expect("migrate real declaration on populated estate");
        assert_eq!(
            storage.current_schema_version_for(KIT_ID).expect("stored version"),
            4,
            "stored version for {KIT_ID} must stay 4"
        );
    }

    let conn = open_read_only(&path);
    assert!(
        index_entry(&conn, INDEX_NAME).is_some(),
        "reopen with the real declaration did not create {INDEX_NAME}"
    );
    let after = raw_rows(&conn);
    assert_eq!(after, before, "reopen must not change any checkpoint row");
}

/// T4. The sweep's bitmask read uses the partial index when the mask is the
/// index's mask, and does not when it is not. The positive case binds 65537;
/// the control binds 1, which the index predicate does not imply.
///
/// Same shape as the LocusKit precedent
/// (`packages/kits/LocusKit/rust/tests/integration/kg_fact_vector_holder_index_tests.rs`,
/// `holder_reads_use_the_partial_index`): prepare the `EXPLAIN QUERY PLAN`
/// statement, then bind. Detail text is column 3 of each plan row.
#[test]
fn explain_plan_uses_shared_rows_retained_index_only_for_its_predicate() {
    let scratch = ScratchDir::new("sharedrows-plan");
    let path = scratch.file(&format!("ixstate-{}.sqlite3", Uuid::new_v4()));
    populate_pre_index_estate(&path);
    reopen_with_real_declaration(&path);

    let conn = open_read_only(&path);
    let plan = |mask: i64| -> Vec<String> {
        let mut stmt = conn
            .prepare(&format!("EXPLAIN QUERY PLAN {RETAINED_QUERY}"))
            .expect("prepare explain");
        stmt.query_map(rusqlite::params![mask, mask], |row| row.get::<_, String>(3))
            .expect("run explain")
            .map(|detail| detail.expect("plan row"))
            .collect()
    };

    let retained = plan(RETAINED_MASK);
    assert!(
        retained.iter().any(|detail| detail.contains(INDEX_NAME)),
        "mask {RETAINED_MASK} plan does not use {INDEX_NAME}: {retained:?}"
    );

    let control = plan(1);
    assert!(
        !control.iter().any(|detail| detail.contains(INDEX_NAME)),
        "mask 1 plan must not use {INDEX_NAME} (predicate not implied): {control:?}"
    );
}

/// T5. On the populated estate after reopen, the release sweep returns exactly
/// the owed tombstones: `c` and `d`. `a` is live and `b` is removed without
/// the retained bit. This passes before and after the index exists; it pins
/// the sweep's result so the index cannot change which rows it returns.
#[test]
fn shared_rows_retained_content_ids_returns_exactly_the_owed_rows() {
    let scratch = ScratchDir::new("sharedrows-sweep");
    let path = scratch.file(&format!("ixstate-{}.sqlite3", Uuid::new_v4()));
    populate_pre_index_estate(&path);
    reopen_with_real_declaration(&path);

    // A fresh instance reads only the tables declared on it: register the
    // checkpoint declaration (migrated by the reopen above) through
    // `open_existing` before the sweep reads `corpus_index_state`.
    let storage = open_sqlite(&path);
    storage
        .open_existing(&CorpusIndexStateStore::schema_declaration())
        .expect("open_existing index-state declaration");
    let store = CorpusIndexStateStore::new(Arc::clone(&storage));
    let owed = store
        .shared_rows_retained_content_ids()
        .expect("shared_rows_retained_content_ids");
    assert_eq!(owed, vec!["c".to_string(), "d".to_string()]);
}

/// T6. A version-1 estate opens with the real declaration. The index is
/// created after the ladder adds `operational_bitmap`, so a `migrate` error
/// here is the open failing on a v1 estate. After the open the stored version
/// is 4, every row is intact with bitmap 0, a tombstone marked afterwards is
/// swept, the plan uses the index and `integrity_check` is ok (it checks each
/// index against its table, partial predicate included).
#[test]
fn version_one_estate_opens_gains_index_and_keeps_rows() {
    let scratch = ScratchDir::new("sharedrows-v1");
    let path = scratch.file(&format!("ixstate-{}.sqlite3", Uuid::new_v4()));
    {
        let storage = open_sqlite(&path);
        storage.migrate(&version_one_declaration()).expect("migrate v1 declaration");
        for content_id in ["a", "b", "c"] {
            let mut values: BTreeMap<String, TypedValue> = BTreeMap::new();
            values.insert("content_id".into(), TypedValue::Text(content_id.to_string()));
            values.insert("revision".into(), TypedValue::Int(2));
            values.insert("digest".into(), TypedValue::Text(format!("digest-{content_id}")));
            values.insert("index_version".into(), TypedValue::Int(1));
            values.insert("applied_cursor".into(), TypedValue::Null);
            values.insert("updated_at".into(), TypedValue::Timestamp(NOW));
            storage
                .row_store()
                .upsert("corpus_index_state", values, &["content_id".to_string()])
                .expect("write v1 row");
        }
        assert_eq!(storage.current_schema_version_for(KIT_ID).expect("stored version"), 1);
    }
    assert!(
        index_entry(&open_read_only(&path), INDEX_NAME).is_none(),
        "the v1 estate must not carry {INDEX_NAME} before the reopen"
    );

    {
        let storage = open_sqlite(&path);
        storage
            .migrate(&CorpusIndexStateStore::schema_declaration())
            .expect("open a v1 estate with the real declaration");
        assert_eq!(
            storage.current_schema_version_for(KIT_ID).expect("stored version"),
            4,
            "the ladder must take the v1 estate to 4"
        );
        let store = CorpusIndexStateStore::new(Arc::clone(&storage));
        for content_id in ["a", "b", "c"] {
            let row = store
                .state(content_id)
                .expect("read row")
                .unwrap_or_else(|| panic!("row {content_id} vanished on the v1 open"));
            // The v1 -> v2 step adds the column with its default.
            assert_eq!(row, checkpoint(content_id, 0), "row {content_id} after the v1 open");
        }
        store.soft_remove("c", NOW, true).expect("soft_remove after the ladder");
        assert_eq!(
            store.shared_rows_retained_content_ids().expect("sweep read"),
            vec!["c".to_string()]
        );
    }

    let conn = open_read_only(&path);
    assert!(index_entry(&conn, INDEX_NAME).is_some(), "the v1 open did not create {INDEX_NAME}");
    let mut stmt = conn
        .prepare(&format!("EXPLAIN QUERY PLAN {RETAINED_QUERY}"))
        .expect("prepare explain");
    let plan: Vec<String> = stmt
        .query_map(rusqlite::params![RETAINED_MASK, RETAINED_MASK], |row| row.get::<_, String>(3))
        .expect("run explain")
        .map(|detail| detail.expect("plan row"))
        .collect();
    assert!(
        plan.iter().any(|detail| detail.contains(INDEX_NAME)),
        "mask {RETAINED_MASK} plan does not use {INDEX_NAME}: {plan:?}"
    );
    let integrity: Vec<String> = conn
        .prepare("PRAGMA integrity_check")
        .expect("prepare integrity_check")
        .query_map([], |row| row.get::<_, String>(0))
        .expect("run integrity_check")
        .map(|line| line.expect("integrity row"))
        .collect();
    assert_eq!(integrity, vec!["ok".to_string()], "integrity_check");
}
