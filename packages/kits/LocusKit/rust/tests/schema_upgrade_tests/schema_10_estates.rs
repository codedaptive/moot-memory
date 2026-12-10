//! Schema-10 files: one lands at the current version, one stamped 12 is refused, and one
//! stamped current without the ladder is repaired by replaying it. Over 150 lines: the
//! schema-10 declaration (one function of 112 lines) is used only by these three tests.

use locus_kit::schema;
use locus_kit::schema::SCHEMA_VERSION;
use persistence_kit::generated_column::GeneratedColumn;
use persistence_kit::generated_column::GeneratedExpression;
use persistence_kit::schema::ColumnDeclaration;
use persistence_kit::schema::SchemaDeclaration;
use persistence_kit::sqlite::SqliteStorage;
use persistence_kit::storage::BackendConfiguration;
use persistence_kit::storage::EstateConfiguration;
use persistence_kit::types::ColumnType;
use persistence_kit::Storage;
use std::sync::Arc;
use uuid::Uuid;

use super::support::*;

/// The schema-10 shape of the tables the hop touches: drawers through `content_fingerprint`,
/// kg_facts without the identity trio, container_fingerprints without
/// `operationalAND`.
fn schema_10() -> SchemaDeclaration {
    SchemaDeclaration::new(
        "LocusKit",
        10,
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
                ],
                &["id"],
            )
            // The four drawers projections the v10 DDL created.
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
                ],
                &["id"],
            )
            // The kg_facts state projection the v10 DDL created.
            .with_generated_columns(vec![GeneratedColumn::new(
                "g_state_cluster",
                ColumnType::Int,
                GeneratedExpression::BitAnd(
                    Box::new(GeneratedExpression::Column("adjectiveBitmap".to_string())),
                    Box::new(GeneratedExpression::Literal(0x3F)),
                ),
            )]),
            table(
                "container_fingerprints",
                vec![
                    ColumnDeclaration::text("wing"),
                    ColumnDeclaration::text("room"),
                    ColumnDeclaration::bitmap("adjectiveOR"),
                    ColumnDeclaration::bitmap("operationalOR"),
                    ColumnDeclaration::bitmap("provenanceOR"),
                    ColumnDeclaration::timestamp("updatedAt"),
                ],
                &["wing", "room"],
            ),
        ],
    )
}

#[test]
fn schema_10_estate_lands_at_current_with_only_surviving_deltas() {
    let db = TempDb::new();
    {
        let storage = open(&db.path);
        storage.open(&schema_10()).expect("stamp schema 10");
        assert_eq!(storage.current_schema_version_for("LocusKit").unwrap(), 10);
        storage.close().unwrap();
    }
    let storage = open(&db.path);
    storage.open(&schema::schema()).expect("open at the current version");
    assert_eq!(storage.current_schema_version_for("LocusKit").unwrap(), SCHEMA_VERSION);
    assert_eq!(SCHEMA_VERSION, 24);

    // v19 additions.
    assert!(columns_exist(&storage, "encoder_models", &["model_id", "is_active"]), "encoder_models present");
    assert!(columns_exist(&storage, "drawers", &["ssc_facts"]), "ssc_facts present");
    assert!(columns_exist(&storage, "fact_extractor_models", &["recipe_id", "is_active"]));
    assert!(columns_exist(&storage, "kg_facts", &[
        "evidenceQuote", "evidenceStart", "evidenceEnd", "sourceDigest",
        "extractorProviderID", "extractorModelID", "searchProjection", "searchProjectionVersion",
    ]));
    // Surviving v11–v15 deltas.
    assert!(columns_exist(&storage, "drawers", &["subject", "subject_pipeline_version", "subject_at"]));
    assert!(columns_exist(&storage, "kg_facts", &["addedBy", "foreignSourceKey", "foreignRecordID"]));
    assert!(columns_exist(&storage, "container_fingerprints", &["operationalAND"]));
    assert!(columns_exist(&storage, "recall_trace", &["door", "composition", "laneRanks"]));
    // Retired objects never created.
    assert!(!columns_exist(&storage, "drawers", &["distilled"]), "distilled must not appear");
    assert!(!columns_exist(&storage, "drawers", &["distilled_source_digest"]));
    assert!(!columns_exist(&storage, "drawers", &["adornment"]));
    // Table absence is read from the catalog, errors propagating, so a
    // refused or failed read cannot pass for "absent". The `drawers` check
    // proves the probe reports a table the schema does create.
    assert!(storage.table_exists("drawers").unwrap(), "drawers must exist");
    assert!(!storage.table_exists("adornments").unwrap(), "adornments table must not appear");
    assert!(!storage.table_exists("adornment_minters").unwrap(), "adornment_minters must not appear");
    storage.close().unwrap();
}

#[test]
fn a_pre_release_estate_at_12_is_refused_by_the_runner_not_stamped_current() {
    let db = TempDb::new();
    {
        // A pre-release estate: schema-10 tables with the ledger at 12, stamped without the ladder.
        let stamp = open(&db.path);
        stamp.open(&schema_10()).expect("stamp schema 10");
        stamp.close().unwrap();
        let beta = open(&db.path);
        beta.open(&SchemaDeclaration::new("LocusKit", 12, schema_10().tables)).expect("stamp 12");
        assert_eq!(beta.current_schema_version_for("LocusKit").unwrap(), 12);
        beta.close().unwrap();
    }
    let storage = open(&db.path);
    assert!(storage.open(&schema::schema()).is_err(), "a ladder hole must be refused");
    assert_eq!(storage.current_schema_version_for("LocusKit").unwrap(), 12, "the ledger must not move");
    assert!(!columns_exist(&storage, "drawers", &["ssc_facts"]));
}

fn open_sqlite(path: &str) -> SqliteStorage {
    let config = EstateConfiguration::new(
        Uuid::new_v4(),
        BackendConfiguration::Sqlite { path: path.to_string(), busy_timeout_secs: 5.0 },
    );
    SqliteStorage::new(config).expect("sqlite storage")
}

#[test]
fn an_estate_stamped_current_without_the_v19_objects_is_repaired_by_replaying_the_ladder() {
    let db = TempDb::new();
    {
        // An estate stamped current with schema-10 tables: the ledger says current, the shape does not.
        let stamp = open(&db.path);
        stamp.open(&schema_10()).expect("stamp schema 10");
        stamp.close().unwrap();
        let blind = open(&db.path);
        blind
            .open(&SchemaDeclaration::new("LocusKit", SCHEMA_VERSION, schema_10().tables))
            .expect("stamp 20 blind");
        assert_eq!(blind.current_schema_version_for("LocusKit").unwrap(), SCHEMA_VERSION);
        blind.close().unwrap();
    }
    let sqlite = open_sqlite(&db.path);
    let declaration = schema::schema();
    sqlite.open(&declaration).expect("current: nothing to migrate");
    let missing = sqlite.missing_ladder_columns(&declaration, schema::SUPPORTED_UPGRADE_FLOOR).unwrap();
    assert!(missing.iter().any(|c| c.table == "drawers" && c.column == "ssc_facts"));
    assert!(missing.iter().any(|c| c.table == "kg_facts" && c.column == "evidenceQuote"));
    sqlite.replay_ladder(&declaration, schema::SUPPORTED_UPGRADE_FLOOR).expect("replay");
    assert!(sqlite.missing_ladder_columns(&declaration, schema::SUPPORTED_UPGRADE_FLOOR).unwrap().is_empty());
    let storage: Arc<dyn Storage> = Arc::new(sqlite);
    assert!(columns_exist(&storage, "drawers", &["ssc_facts", "subject", "subject_pipeline_version", "subject_at"]));
    assert!(columns_exist(&storage, "kg_facts", &["addedBy", "foreignSourceKey", "foreignRecordID", "evidenceQuote", "sourceDigest", "searchProjection"]));
    assert!(columns_exist(&storage, "container_fingerprints", &["operationalAND"]));
    assert!(!columns_exist(&storage, "drawers", &["distilled"]), "the replay never resurrects retired objects");
    assert_eq!(storage.current_schema_version_for("LocusKit").unwrap(), SCHEMA_VERSION);
}
