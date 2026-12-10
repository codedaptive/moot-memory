//! Joins LocusKit's real ladder with PersistenceKit's SQLite/PostgreSQL
//! backends and native catalogs. Twins SchemaV24IndexDropIntegrationTests.

use std::collections::{BTreeMap, BTreeSet};
use std::process::Command;
use locus_kit::schema;
use persistence_kit::pg_test_support::TestDatabase;
use persistence_kit::predicate::OrderClause;
use persistence_kit::schema::SchemaDeclaration;
use persistence_kit::sqlite::SqliteStorage;
use persistence_kit::storage::{BackendConfiguration, EstateConfiguration};
use persistence_kit::types::{Column, ColumnType, TypedValue};
use persistence_kit::{sqlite_open_v2, PostgresStorage, Storage};
use rusqlite::OpenFlags;
use crate::scratch::ScratchDir;
use uuid::Uuid;

type Rows = BTreeMap<String, Vec<BTreeMap<String, TypedValue>>>;
const NOW: i64 = 1_700_000_000_000;
const OLD: [&str; 3] = [
    "idx_drawers_span_debt", "idx_kg_facts_vector_debt", "idx_kg_facts_vector_holders",
];
const KEPT: [&str; 6] = [
    "idx_drawers_span_debt_bytes", "idx_kg_facts_vector_debt_bytes",
    "idx_kg_facts_vector_holders_bytes", "idx_drawers_active_id_bytes",
    "idx_drawers_span_debt_count", "idx_kg_facts_vector_debt_count",
];
const LEGACY: [(&str, &str, &str); 3] = [
    ("idx_drawers_span_debt", "drawers", r#"("tombstonedAt", "id") WHERE ("tombstonedAt" IS NULL AND "content" != '' AND ("operationalBitmap" & 134217728) = 0)"#),
    ("idx_kg_facts_vector_debt", "kg_facts", r#"("id") WHERE ("g_state_cluster" < 16 AND ("operationalBitmap" & 16384) = 0)"#),
    ("idx_kg_facts_vector_holders", "kg_facts", r#"("g_state_cluster", "id") WHERE ("g_state_cluster" >= 16 AND ("operationalBitmap" & 16384) = 16384)"#),
];
const PG_CATALOG: &str = "SELECT indexname::text FROM pg_indexes WHERE schemaname = 'moot' ORDER BY indexname";

// v24 changes only indices, so these are the historical v23 tables. Stamping
// uses no ladder, before the real current declaration performs the upgrade.
fn schema_23() -> SchemaDeclaration {
    let mut declaration = schema::schema();
    declaration.version = 23;
    declaration.migrations.clear();
    declaration
}

fn legacy_ddl(prefix: &str) -> Vec<String> {
    LEGACY.iter().map(|(name, table, suffix)| {
        format!("CREATE INDEX \"{name}\" ON {prefix}\"{table}\" {suffix}")
    }).collect()
}

fn sqlite(path: &str) -> SqliteStorage {
    SqliteStorage::new(EstateConfiguration::new(Uuid::new_v4(), BackendConfiguration::Sqlite {
        path: path.into(), busy_timeout_secs: 5.0,
    })).expect("SQLite fixture storage")
}

fn postgres(url: &str) -> PostgresStorage {
    PostgresStorage::new(EstateConfiguration::new(Uuid::new_v4(), BackendConfiguration::Postgresql {
        connection_string: url.into(), pool_size: 2,
        connection_timeout_secs: 5.0, idle_timeout_secs: 30.0,
    })).expect("PostgreSQL fixture storage")
}

fn seed(storage: &dyn Storage) {
    let declaration = schema::schema();
    for (table_name, count) in [("drawers", 3), ("kg_facts", 2)] {
        let table = declaration.tables.iter().find(|table| table.name == table_name).unwrap();
        for index in 0..count {
            let mut row = BTreeMap::new();
            for column in &table.columns {
                let value = if column.nullable { TypedValue::Null }
                    else if let Some(value) = &column.default_value { value.clone() }
                    else { match column.column_type {
                        ColumnType::Text => TypedValue::Text(String::new()),
                        ColumnType::Int => TypedValue::Int(0),
                        ColumnType::Bitmap => TypedValue::Bitmap(0),
                        ColumnType::Timestamp => TypedValue::Timestamp(NOW),
                        _ => panic!("unexpected fixture column {}", column.name),
                    }};
                row.insert(column.name.clone(), value);
            }
            row.insert("id".into(), TypedValue::Text(format!("00000000-0000-4000-8000-00000000000{index}")));
            if table_name == "drawers" {
                row.insert("content".into(), TypedValue::Text(["first drawer — é", "second drawer", "retired drawer"][index].into()));
                row.insert("parent_node_id".into(), TypedValue::Text("00000000-0000-4000-8000-000000000010".into()));
                row.insert("addedBy".into(), TypedValue::Text("v23-fixture".into()));
                row.insert("embeddingModelID".into(), TypedValue::Text("fixture-v1".into()));
                if index == 1 { row.insert("operationalBitmap".into(), TypedValue::Bitmap(134217728)); }
                if index == 2 { row.insert("tombstonedAt".into(), TypedValue::Timestamp(NOW)); }
            } else {
                row.insert("subject".into(), TypedValue::Text(["sky", "sun"][index].into()));
                row.insert("predicate".into(), TypedValue::Text("is".into()));
                row.insert("object".into(), TypedValue::Text(["blue", "bright"][index].into()));
                row.insert("sourceDrawerID".into(), TypedValue::Text("00000000-0000-4000-8000-000000000000".into()));
                row.insert("evidenceQuote".into(), TypedValue::Text(["blue sky", "bright sun"][index].into()));
                if index == 1 {
                    row.insert("adjectiveBitmap".into(), TypedValue::Bitmap(16));
                    row.insert("operationalBitmap".into(), TypedValue::Bitmap(16384));
                }
            }
            storage.row_store().insert(table_name, row).expect("seed historical row");
        }
    }
    storage.row_store().insert("manifest", BTreeMap::from([
        ("key".into(), TypedValue::Text("v24-fixture".into())),
        ("value".into(), TypedValue::Text("keep me — é".into())),
    ])).expect("seed manifest row");
}

fn snapshot(storage: &dyn Storage) -> Rows {
    schema::schema().tables.iter().map(|table| {
        let order: Vec<_> = table.primary_key.iter()
            .map(|key| OrderClause::ascending(Column::new(&table.name, key))).collect();
        let rows = storage.row_store().query(&table.name, None, &order, None, None)
            .expect("snapshot every Locus table").into_iter().map(|row| row.values).collect();
        (table.name.clone(), rows)
    }).collect()
}

fn require_populated(rows: &Rows) {
    assert_eq!(rows["drawers"].len(), 3);
    assert_eq!(rows["kg_facts"].len(), 2);
    assert_eq!(rows["manifest"], vec![BTreeMap::from([
        ("key".into(), TypedValue::Text("v24-fixture".into())),
        ("value".into(), TypedValue::Text("keep me — é".into())),
    ])]);
    assert_eq!(rows["drawers"].iter().map(|row| row.get("content")).collect::<Vec<_>>(),
        vec![Some(&TypedValue::Text("first drawer — é".into())),
             Some(&TypedValue::Text("second drawer".into())),
             Some(&TypedValue::Text("retired drawer".into()))]);
    assert_eq!(rows["kg_facts"].iter().map(|row| row.get("object")).collect::<Vec<_>>(),
        vec![Some(&TypedValue::Text("blue".into())), Some(&TypedValue::Text("bright".into()))]);
}

fn sqlite_catalog(path: &str) -> BTreeSet<String> {
    let connection = sqlite_open_v2(path, OpenFlags::SQLITE_OPEN_READ_ONLY).unwrap().unwrap();
    let mut statement = connection.prepare("SELECT name FROM sqlite_master WHERE type = 'index' ORDER BY name").unwrap();
    let names = statement.query_map([], |row| row.get(0)).unwrap().map(Result::unwrap).collect();
    names
}

// psql is the existing make pg-up fixture's client, not a new driver package.
// --dbname accepts a connection URI; PGDATABASE would treat it as a literal
// database name. -X ignores user rc files; SQL errors cannot become empty catalogs.
fn pg_strings(url: &str, sql: &str) -> Vec<String> {
    let output = Command::new("psql")
        .args(["--dbname", url, "-X", "-q", "-A", "-t", "-v", "ON_ERROR_STOP=1", "-c", sql])
        .output().expect("psql from the PostgreSQL fixture must be available");
    assert!(output.status.success(), "psql catalog/fixture SQL failed: {}", String::from_utf8_lossy(&output.stderr));
    String::from_utf8(output.stdout).expect("UTF-8 catalog output")
        .lines().map(str::to_owned).collect()
}

fn require_before(names: &BTreeSet<String>) {
    for name in OLD.into_iter().chain(KEPT) { assert!(names.contains(name), "missing pre-state index {name}"); }
}

fn require_after(names: &BTreeSet<String>, before: Option<&BTreeSet<String>>) {
    for name in OLD { assert!(!names.contains(name), "legacy index survived: {name}"); }
    for name in KEPT { assert!(names.contains(name), "required index lost: {name}"); }
    if let Some(before) = before {
        let expected: BTreeSet<_> = before.iter().filter(|name| !OLD.contains(&name.as_str())).cloned().collect();
        assert_eq!(*names, expected, "only the three legacy indices may disappear");
    }
}

#[test]
fn sqlite_23_reopens_24_dropping_only_legacy_indices_and_preserving_rows() {
    let scratch = ScratchDir::new("v24-index-drop");
    let path = scratch.file("estate.sqlite");
    let before_rows = {
        let storage = sqlite(&path);
        storage.open(&schema_23()).unwrap();
        seed(&storage);
        assert_eq!(storage.current_schema_version_for("LocusKit").unwrap(), 23);
        let rows = snapshot(&storage);
        require_populated(&rows);
        storage.close().unwrap();
        rows
    };
    {
        let connection = sqlite_open_v2(&path, OpenFlags::SQLITE_OPEN_READ_WRITE).unwrap().unwrap();
        for sql in legacy_ddl("") { connection.execute_batch(&sql).unwrap(); }
    }
    let before_names = sqlite_catalog(&path);
    require_before(&before_names);
    let storage = sqlite(&path);
    storage.open(&schema::schema()).expect("real v23 to v24 SQLite open");
    assert_eq!(storage.current_schema_version_for("LocusKit").unwrap(), 24);
    let after_rows = snapshot(&storage);
    require_populated(&after_rows);
    assert_eq!(after_rows, before_rows);
    require_after(&sqlite_catalog(&path), Some(&before_names));
    storage.close().unwrap();
}

#[test]
fn live_postgresql_23_drops_only_legacy_indices_and_preserves_rows() {
    let Some(database) = TestDatabase::from_env("live_postgresql_23_drops_only_legacy_indices_and_preserves_rows") else { return; };
    let before_rows = {
        let storage = postgres(&database);
        storage.open(&schema_23()).unwrap();
        seed(&storage);
        assert_eq!(storage.current_schema_version_for("LocusKit").unwrap(), 23);
        let rows = snapshot(&storage);
        require_populated(&rows);
        storage.close().unwrap();
        rows
    };
    for sql in legacy_ddl("moot.") { pg_strings(&database, &sql); }
    let before_names = pg_strings(&database, PG_CATALOG).into_iter().collect();
    require_before(&before_names);
    let storage = postgres(&database);
    storage.open(&schema::schema()).expect("real v23 to v24 PostgreSQL open");
    assert_eq!(storage.current_schema_version_for("LocusKit").unwrap(), 24);
    let after_rows = snapshot(&storage);
    require_populated(&after_rows);
    assert_eq!(after_rows, before_rows);
    let after_names = pg_strings(&database, PG_CATALOG).into_iter().collect();
    require_after(&after_names, Some(&before_names));
    storage.close().unwrap();
}

#[test]
fn live_postgresql_fresh_estate_replays_ladder_24_with_absent_legacy_indices() {
    let Some(database) = TestDatabase::from_env("live_postgresql_fresh_estate_replays_ladder_24_with_absent_legacy_indices") else { return; };
    assert!(pg_strings(&database, PG_CATALOG).is_empty());
    let storage = postgres(&database);
    // Fresh open applies all six real hops. The three IF EXISTS drops must
    // succeed even though the historical indices have never existed here.
    storage.open(&schema::schema()).expect("fresh PostgreSQL six-hop ladder");
    assert_eq!(storage.current_schema_version_for("LocusKit").unwrap(), 24);
    let names = pg_strings(&database, PG_CATALOG).into_iter().collect();
    require_after(&names, None);
    seed(&storage);
    require_populated(&snapshot(&storage));
    storage.close().unwrap();
}
