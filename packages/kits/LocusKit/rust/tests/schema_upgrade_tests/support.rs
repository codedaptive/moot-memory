//! Fixtures shared by the schema-upgrade tests: the scratch SQLite path, the storage opener,
//! the table builder, the schema-19 declaration shape and the column-existence probe.
//! Over 150 lines: `schema_19` is one 110-line declaration that three test files share.

use persistence_kit::generated_column::GeneratedColumn;
use persistence_kit::generated_column::GeneratedExpression;
use persistence_kit::predicate::StoragePredicate;
use persistence_kit::schema::ColumnDeclaration;
use persistence_kit::schema::SchemaDeclaration;
use persistence_kit::schema::TableDeclaration;
use persistence_kit::sqlite::SqliteStorage;
use persistence_kit::storage::BackendConfiguration;
use persistence_kit::storage::EstateConfiguration;
use persistence_kit::types::ColumnType;
use persistence_kit::types::TypedValue;
use persistence_kit::Storage;
use std::collections::BTreeMap;
use std::sync::Arc;
use crate::scratch::ScratchDir;
use uuid::Uuid;

/// A SQLite path inside a per-test scratch directory. The directory, and the
/// `-wal` / `-shm` siblings inside it, are removed when the guard drops. Bind
/// the guard before any storage opened on `path`: locals drop in reverse order,
/// so the storage closes before the directory goes.
pub(super) struct TempDb {
    pub(super) path: String,
    _scratch: ScratchDir,
}

impl TempDb {
    pub(super) fn new() -> Self {
        let scratch = ScratchDir::new("schema-upgrade");
        let path = scratch.file("schema_upgrade.db");
        TempDb { path, _scratch: scratch }
    }
}

pub(super) fn open(path: &str) -> Arc<dyn Storage> {
    let config = EstateConfiguration::new(
        Uuid::new_v4(),
        BackendConfiguration::Sqlite { path: path.to_string(), busy_timeout_secs: 5.0 },
    );
    Arc::new(SqliteStorage::new(config).expect("sqlite storage"))
}

pub(super) fn table(name: &str, columns: Vec<ColumnDeclaration>, pk: &[&str]) -> TableDeclaration {
    TableDeclaration {
        name: name.to_string(),
        columns,
        primary_key: pk.iter().map(|s| s.to_string()).collect(),
        unique_constraints: Vec::new(),
        generated_columns: Vec::new(),
        append_only: false,
        hashable: false,
    }
}

/// The schema-19 shape of the tables the v19 → v20 hop modifies: drawers with
/// the v12 subject trio and the v19 ssc_facts column; kg_facts with the v13
/// identity trio but none of the v20 extraction columns. Used to prove the hop
/// preserves pre-existing rows and stamps declared defaults on all twelve new
/// columns.
pub(super) fn schema_19() -> SchemaDeclaration {
    SchemaDeclaration::new(
        "LocusKit",
        19,
        vec![
            table(
                "drawers",
                vec![
                    ColumnDeclaration::text("id"),
                    ColumnDeclaration::text("content"),
                    ColumnDeclaration::text("parent_node_id"),
                    ColumnDeclaration::text("sourceFile").nullable(),
                    ColumnDeclaration::int("chunkIndex").nullable(),
                    ColumnDeclaration::text("addedBy"),
                    ColumnDeclaration::timestamp("filedAt"),
                    ColumnDeclaration::timestamp("eventTime").nullable(),
                    ColumnDeclaration::text("embeddingModelID"),
                    ColumnDeclaration::timestamp("tombstonedAt").nullable(),
                    ColumnDeclaration::text("removedByBatch").nullable(),
                    ColumnDeclaration::bitmap("provenance"),
                    ColumnDeclaration::bitmap("adjectiveBitmap"),
                    ColumnDeclaration::bitmap("operationalBitmap"),
                    ColumnDeclaration::text("lineageID"),
                    ColumnDeclaration::text("udcCode"),
                    ColumnDeclaration::text("udcFacets").nullable(),
                    ColumnDeclaration::text("wikidataQID").nullable(),
                    ColumnDeclaration::text("wikidataQidsSecondary").nullable(),
                    ColumnDeclaration::json("ext").nullable(),
                    ColumnDeclaration::text("keyID").nullable(),
                    ColumnDeclaration::blob("content_hash").nullable(),
                    ColumnDeclaration::blob("content_fingerprint").nullable(),
                    // v12: subject trio added by the v10 → v19 hop.
                    ColumnDeclaration::text("subject").nullable(),
                    ColumnDeclaration::text("subject_pipeline_version").nullable(),
                    ColumnDeclaration::timestamp("subject_at").nullable(),
                    // v19: enrichment column added by the v10 → v19 hop.
                    ColumnDeclaration::text("ssc_facts").nullable(),
                ],
                &["id"],
            )
            // The four drawers projections the v19 DDL created.
            .with_generated_columns(vec![
                GeneratedColumn::new(
                    "g_state_cluster",
                    ColumnType::Int,
                    GeneratedExpression::BitAnd(
                        Box::new(GeneratedExpression::Column("adjectiveBitmap".to_string())),
                        Box::new(GeneratedExpression::Literal(0x3F)),
                    ),
                ),
                GeneratedColumn::new(
                    "g_provenance_source",
                    ColumnType::Int,
                    GeneratedExpression::BitAnd(
                        Box::new(GeneratedExpression::Column("provenance".to_string())),
                        Box::new(GeneratedExpression::Literal(0xF)),
                    ),
                ),
                GeneratedColumn::new(
                    "g_provenance_confirmation",
                    ColumnType::Int,
                    GeneratedExpression::BitAnd(
                        Box::new(GeneratedExpression::ShiftRight(
                            Box::new(GeneratedExpression::Column("provenance".to_string())),
                            4,
                        )),
                        Box::new(GeneratedExpression::Literal(0x7)),
                    ),
                ),
                GeneratedColumn::new(
                    "g_operational_channel",
                    ColumnType::Int,
                    GeneratedExpression::BitAnd(
                        Box::new(GeneratedExpression::Column("operationalBitmap".to_string())),
                        Box::new(GeneratedExpression::Literal(0xF)),
                    ),
                ),
            ]),
            table(
                "kg_facts",
                vec![
                    ColumnDeclaration::text("id"),
                    ColumnDeclaration::text("subject"),
                    ColumnDeclaration::text("predicate"),
                    ColumnDeclaration::text("object"),
                    ColumnDeclaration::text("sourceDrawerID"),
                    ColumnDeclaration::bitmap("adjectiveBitmap"),
                    ColumnDeclaration::bitmap("operationalBitmap"),
                    ColumnDeclaration::bitmap("provenanceBitmap"),
                    ColumnDeclaration::timestamp("filedAt"),
                    ColumnDeclaration::json("ext").nullable(),
                    // v13: identity trio added by the v10 → v19 hop.
                    ColumnDeclaration::text("addedBy"),
                    ColumnDeclaration::text("foreignSourceKey"),
                    ColumnDeclaration::text("foreignRecordID"),
                ],
                &["id"],
            )
            // The kg_facts state projection the v19 DDL created.
            .with_generated_columns(vec![GeneratedColumn::new(
                "g_state_cluster",
                ColumnType::Int,
                GeneratedExpression::BitAnd(
                    Box::new(GeneratedExpression::Column("adjectiveBitmap".to_string())),
                    Box::new(GeneratedExpression::Literal(0x3F)),
                ),
            )]),
        ],
    )
}

/// True when every column exists on `table`. Probed with an UPDATE whose
/// predicate never matches. The SET targets are column names, not
/// expressions, so SQLite resolves each one against the table when the
/// statement is prepared: an unknown column fails with "no such column" and a
/// missing table with "no such table", whether or not any row matches. The
/// probe reads no value, so it does not depend on how a SELECT treats an
/// unresolved name; PersistenceKit turns that fallback off (B-31).
pub(super) fn columns_exist(storage: &Arc<dyn Storage>, table: &str, columns: &[&str]) -> bool {
    let values: BTreeMap<String, TypedValue> = columns
        .iter()
        .map(|c| (c.to_string(), TypedValue::Null))
        .collect();
    storage
        .row_store()
        .update(table, values, &StoragePredicate::IsFalse)
        .is_ok()
}
