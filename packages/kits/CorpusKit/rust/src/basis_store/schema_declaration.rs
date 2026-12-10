// schema_declaration.rs: `BasisStore::schema_declaration`, the basis table and its migration ladder.

use super::BasisStore;
use persistence_kit::{ColumnDeclaration, Migration, SchemaDeclaration, SchemaOperation, TableDeclaration, TypedValue};

impl BasisStore {
    /// Additive schema declaration for the basis-persistence table.
    ///
    /// v3 adds `part_index` as the third component of the primary key, lifting
    /// the single-blob 1 GB ceiling by chunking large bases into multiple rows
    /// Not append-only: a retrain replaces all parts in place.
    pub fn schema_declaration() -> SchemaDeclaration {
        SchemaDeclaration::new(
            "CorpusKitBasis",
            4,
            vec![TableDeclaration::new(
                "corpus_provider_basis",
                vec![
                    ColumnDeclaration::text("model_id"),
                    ColumnDeclaration::text("model_version"),
                    // 0-based chunk sequence number. All rows for the same
                    // (model_id, model_version) are loaded in this order and
                    // concatenated to reconstruct the full basis blob.
                    ColumnDeclaration::int("part_index")
                        .with_default(TypedValue::Int(0)),
                    // BLOB: one chunk of the raw little-endian basis bytes.
                    ColumnDeclaration::blob("basis"),
                    // TIMESTAMP maps to TEXT ISO8601 (schema invariant) — never REAL.
                    // Stored identically on every part row for the same provider key.
                    ColumnDeclaration::timestamp("trained_at"),
                    // INTEGER staleness anchor — NOT a Bool flag.
                    // Stored identically on every part row for the same provider key.
                    ColumnDeclaration::int("trained_chunk_count"),
                    // Nullable forward-compat JSON slot (introduced in v2). 1.0
                    // omits it on upsert and never reads it.
                    ColumnDeclaration::json("ext").nullable(),
                ],
                vec![
                    "model_id".to_string(),
                    "model_version".to_string(),
                    "part_index".to_string(),
                ],
                // appendOnly defaults to off: a retrain replaces all parts.
            )],
        )
        .with_migrations(vec![
            // v2 → v3: add the part_index column (default 0 preserves existing
            // single-blob rows as part 0 of a 1-part basis). This alone is NOT
            // sufficient — see v3 → v4 below.
            Migration {
                from_version: 2,
                to_version: 3,
                operations: vec![SchemaOperation::AddColumn {
                    table: "corpus_provider_basis".to_string(),
                    column: ColumnDeclaration::int("part_index")
                        .with_default(TypedValue::Int(0)),
                }],
            },
            // v3 -> v4: rebuild the table so the primary key includes part_index. SQLite
            // cannot ALTER a primary key, so the v2 -> v3 step alone leaves the old two-column
            // key. This is a separate version so estates already recorded at v3 are repaired
            // too. The source always has the part_index column here, and the SELECT copies
            // each row's own part_index: estates recorded at v3 can hold multi-part bases under
            // the three-column key, and copying them all as part 0 would collide on the new key.
            Migration {
                from_version: 3,
                to_version: 4,
                operations: vec![SchemaOperation::Custom {
                    sqlite: Some(
                        r#"CREATE TABLE "corpus_provider_basis__v4" (
  "model_id" TEXT NOT NULL,
  "model_version" TEXT NOT NULL,
  "part_index" INTEGER NOT NULL DEFAULT 0,
  "basis" BLOB NOT NULL,
  "trained_at" TEXT NOT NULL,
  "trained_chunk_count" INTEGER NOT NULL,
  "ext" BLOB,
  PRIMARY KEY ("model_id", "model_version", "part_index")
);
INSERT INTO "corpus_provider_basis__v4"
  ("model_id", "model_version", "part_index", "basis", "trained_at", "trained_chunk_count", "ext")
  SELECT "model_id", "model_version", "part_index", "basis", "trained_at", "trained_chunk_count", "ext"
  FROM "corpus_provider_basis";
DROP TABLE "corpus_provider_basis";
ALTER TABLE "corpus_provider_basis__v4" RENAME TO "corpus_provider_basis";"#
                            .to_string(),
                    ),
                    postgresql: None,
                }],
            },
        ])
    }
}
