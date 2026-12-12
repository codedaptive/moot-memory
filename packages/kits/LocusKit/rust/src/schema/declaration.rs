// One function of 214 lines; stays whole under the small-files conversion's no-logic-change rule.
use super::*;

/// Build the complete LocusKit schema as a `SchemaDeclaration`.
///
/// `Storage::open(&schema)` creates every table, generated column,
/// append-only trigger, and index from this single value. Returns a
/// fresh declaration on each call so callers may pass it by value
pub fn schema() -> SchemaDeclaration {
    SchemaDeclaration {
        kit_id: KIT_ID.to_string(),
        version: SCHEMA_VERSION,
        tables: vec![
            drawers_table(),
            tunnels_table(),
            diary_table(),
            manifest_table(),
            kg_facts_table(),
            proposals_table(),
            associations_table(),
            learned_references_table(),
            source_catalog_table(),
            node_bundles_table(),
            container_fingerprints_table(),
            recall_trace_table(),
            keys_table(),
            nodes_table(),
            erasure_ledger_table(),
            persistence_kit::snapshot_registry::registry_table_declaration(),
            persistence_kit::snapshot_registry::attestations_table_declaration(),
            // The span-encoder registry (Encoder Rerank Program, v19).
            encoder_models_table(),
            // Distilled Fact Extraction provider/model registry (v20).
            fact_extractor_models_table(),
        ],
        indices: indices(),
        migrations: vec![
            // SEVEN hops: v10 → v19, v19 → v20, v20 → v21, v21 → v22,
            // v22 → v23, v23 → v24 and v24 → v25. A v10 estate (CE
            // 1.0.35/1.0.37) traverses all seven; an estate at 19, 20, 21, 22,
            // 23 or 24 receives only the hops above it. Every operation is idempotent —
            // AddColumn skips a present column (PRAGMA table_info probe),
            // CreateTable and AddIndex are IF NOT EXISTS, DropIndex is IF
            // EXISTS, a rebuild of a table already at its declaration changes
            // nothing. A fresh estate is created at the current layout before
            // the ladder replays, so a hop changes nothing where the declared
            // layout already holds what it adds; the v24 → v25 hop adds the
            // three snapshot HLC columns wherever they are absent: every
            // populated v24 estate, and a fresh estate whose registry
            // declaration does not list them. Populated estates exist at 10, 19, 20, 21, 22, 23 or
            // 24; nothing else is supported here (see `upgrade_path`).
            // Must stay identical to the other port's declaration.
            Migration {
                from_version: SUPPORTED_UPGRADE_FLOOR,
                to_version: 19,
                operations: vec![
                    // v11: AND-aggregate on container_fingerprints. Default -1
                    // (AND identity) so an empty container never falsely
                    // satisfies an AND-check before the first rebuild_all; the
                    // table is derived and recomputed at open.
                    SchemaOperation::AddColumn {
                        table: "container_fingerprints".to_string(),
                        column: ColumnDeclaration::new(
                            "operationalAND",
                            persistence_kit::types::ColumnType::Bitmap,
                        )
                        .with_default(TypedValue::Bitmap(-1)),
                    },
                    // v12: the subject trio. All nullable, no backfill — NULL
                    // `subject` is the backfill-eligibility predicate.
                    SchemaOperation::AddColumn {
                        table: "drawers".to_string(),
                        column: ColumnDeclaration::text("subject").nullable(),
                    },
                    SchemaOperation::AddColumn {
                        table: "drawers".to_string(),
                        column: ColumnDeclaration::text("subject_pipeline_version").nullable(),
                    },
                    SchemaOperation::AddColumn {
                        table: "drawers".to_string(),
                        column: ColumnDeclaration::timestamp("subject_at").nullable(),
                    },
                    // v13: the kg_facts identity trio, NOT NULL DEFAULT '' so a
                    // locally-filed, unanchored fact writes the shape it always
                    // did. The DATA move is kg_fact_identity_backfill, run only
                    // by `mootx01 upgrade`, never a schema operation.
                    SchemaOperation::AddColumn {
                        table: "kg_facts".to_string(),
                        column: ColumnDeclaration::text("addedBy")
                            .with_default(TypedValue::Text(String::new())),
                    },
                    SchemaOperation::AddColumn {
                        table: "kg_facts".to_string(),
                        column: ColumnDeclaration::text("foreignSourceKey")
                            .with_default(TypedValue::Text(String::new())),
                    },
                    SchemaOperation::AddColumn {
                        table: "kg_facts".to_string(),
                        column: ColumnDeclaration::text("foreignRecordID")
                            .with_default(TypedValue::Text(String::new())),
                    },
                    // v14: idx_drawers_filedAt — serves the two drawer reads
                    // ordered by filedAt ascending: the training-corpus ID read
                    // (`active_corpus_content_ids_limited`) and the consolidation
                    // candidate scan (`drawers_eligible_for_consolidation`).
                    // Without it SQLite sorts every matching row before applying
                    // the limit. The recall scan orders by eventTime
                    // (idx_drawers_eventTime).
                    SchemaOperation::AddIndex(IndexDeclaration::new(
                        "idx_drawers_filedAt",
                        "drawers",
                        vec!["filedAt".to_string()],
                    )),
                    // v15: recall_trace lane-attribution trio. Nullable TEXT, no
                    // backfill — NULL is the correct value for rows written
                    // before attribution existed; no query text is stored.
                    SchemaOperation::AddColumn {
                        table: "recall_trace".to_string(),
                        column: ColumnDeclaration::text("door").nullable(),
                    },
                    SchemaOperation::AddColumn {
                        table: "recall_trace".to_string(),
                        column: ColumnDeclaration::text("composition").nullable(),
                    },
                    SchemaOperation::AddColumn {
                        table: "recall_trace".to_string(),
                        column: ColumnDeclaration::text("laneRanks").nullable(),
                    },
                    // v19: the span-encoder registry, CREATE TABLE IF NOT EXISTS
                    // (a no-op when the declared-table pass already created it).
                    SchemaOperation::CreateTable(encoder_models_table()),
                    // v19: ssc_facts — NULL on every existing row, which is the
                    // enrichment stage's "needs facts" predicate; no backfill.
                    SchemaOperation::AddColumn {
                        table: "drawers".to_string(),
                        column: ColumnDeclaration::text("ssc_facts").nullable(),
                    },
                ],
            },
            Migration {
                from_version: 19,
                to_version: 20,
                operations: vec![
                    SchemaOperation::AddColumn { table: "kg_facts".into(), column: ColumnDeclaration::text("evidenceQuote").with_default(TypedValue::Text(String::new())) },
                    SchemaOperation::AddColumn { table: "kg_facts".into(), column: ColumnDeclaration::int("evidenceStart").with_default(TypedValue::Int(-1)) },
                    SchemaOperation::AddColumn { table: "kg_facts".into(), column: ColumnDeclaration::int("evidenceEnd").with_default(TypedValue::Int(-1)) },
                    SchemaOperation::AddColumn { table: "kg_facts".into(), column: ColumnDeclaration::int("evidenceStartUTF8Byte").with_default(TypedValue::Int(-1)) },
                    SchemaOperation::AddColumn { table: "kg_facts".into(), column: ColumnDeclaration::int("evidenceEndUTF8Byte").with_default(TypedValue::Int(-1)) },
                    SchemaOperation::AddColumn { table: "kg_facts".into(), column: ColumnDeclaration::text("sourceDigest").with_default(TypedValue::Text(String::new())) },
                    SchemaOperation::AddColumn { table: "kg_facts".into(), column: ColumnDeclaration::text("extractorProviderID").with_default(TypedValue::Text(String::new())) },
                    SchemaOperation::AddColumn { table: "kg_facts".into(), column: ColumnDeclaration::text("extractorModelID").with_default(TypedValue::Text(String::new())) },
                    SchemaOperation::AddColumn { table: "kg_facts".into(), column: ColumnDeclaration::text("extractorModelVersion").with_default(TypedValue::Text(String::new())) },
                    SchemaOperation::AddColumn { table: "kg_facts".into(), column: ColumnDeclaration::text("extractionSchemaVersion").with_default(TypedValue::Text(String::new())) },
                    SchemaOperation::AddColumn { table: "kg_facts".into(), column: ColumnDeclaration::text("searchProjection").with_default(TypedValue::Text(String::new())) },
                    SchemaOperation::AddColumn { table: "kg_facts".into(), column: ColumnDeclaration::text("searchProjectionVersion").with_default(TypedValue::Text(String::new())) },
                    SchemaOperation::CreateTable(fact_extractor_models_table()),
                ],
            },
            Migration { from_version: 20, to_version: 21, operations: vec![
                SchemaOperation::AddColumn { table: "kg_facts".into(), column: ColumnDeclaration::text("derivation_result_id").nullable() },
            ] },
            // v22 (ADR-037): the template mask. NOT NULL DEFAULT 0, so every
            // existing fact reads "no template recorded"; facts are not
            // rewritten and gain bits only when re-mined.
            Migration { from_version: 21, to_version: 22, operations: vec![
                SchemaOperation::AddColumn { table: "kg_facts".into(), column: ColumnDeclaration::bitmap("template_bitmap") },
            ] },
            Migration {
                from_version: 22,
                to_version: 23,
                operations: vec![
                    // v23 event time. (a) Repair: a row with no event time takes its
                    // creation time. `mootx01 upgrade` counts those rows before the hop
                    // and logs the count. The upgrade never refuses over them.
                    SchemaOperation::Custom {
                        sqlite: Some(EVENT_TIME_REPAIR_SQL.to_string()),
                        postgresql: Some(EVENT_TIME_REPAIR_SQL.to_string()),
                    },
                    // (b) The column is NOT NULL from here on: the declared
                    // layout carries the constraint and the rebuild brings an
                    // existing table to it (SQLite has no ALTER COLUMN; see
                    // SchemaOperation::RebuildTable). Idempotent on a fresh estate.
                    SchemaOperation::RebuildTable { name: "drawers".to_string() },
                    // (c) Every ordering and window reads event time, so it is
                    // indexed like filedAt was.
                    SchemaOperation::AddIndex(IndexDeclaration::new(
                        "idx_drawers_eventTime",
                        "drawers",
                        vec!["eventTime".to_string()],
                    )),
                ],
            },
            // v24 drops the three uncollated debt indices that the `_bytes`
            // byte-order indices replaced. They are no longer declared, and
            // nothing drops an undeclared index, so the hop does. DROP INDEX
            // IF EXISTS: a no-op on a fresh estate, which never had them.
            Migration {
                from_version: 23,
                to_version: 24,
                operations: vec![
                    SchemaOperation::DropIndex { name: "idx_drawers_span_debt".to_string() },
                    SchemaOperation::DropIndex { name: "idx_kg_facts_vector_debt".to_string() },
                    SchemaOperation::DropIndex { name: "idx_kg_facts_vector_holders".to_string() },
                ],
            },
            // v25: the snapshot HLC at full precision (PERSISTENCEKIT_SPEC B-28).
            // Explicit AddColumn, so the hop does not depend on which columns
            // PersistenceKit's `registry_table_declaration` lists. AddColumn skips
            // a present column: idempotent, and a no-op where the declaration
            // already has them. No backfill: a pre-hop row reads 0 in each.
            Migration {
                from_version: 24,
                to_version: 25,
                operations: vec![
                    SchemaOperation::AddColumn { table: "snapshot_registry".to_string(), column: ColumnDeclaration::int("physical_time").with_default(TypedValue::Int(0)) },
                    SchemaOperation::AddColumn { table: "snapshot_registry".to_string(), column: ColumnDeclaration::int("logical_count").with_default(TypedValue::Int(0)) },
                    SchemaOperation::AddColumn { table: "snapshot_registry".to_string(), column: ColumnDeclaration::int("node_id").with_default(TypedValue::Int(0)) },
                ],
            },
        ],
    }
}
