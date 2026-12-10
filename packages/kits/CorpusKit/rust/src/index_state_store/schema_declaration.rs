// schema_declaration.rs: `CorpusIndexStateStore::schema_declaration`, the checkpoint tables, partial index and ladder.

use super::CorpusIndexStateStore;
use super::shared_rows_retained_predicate;
use persistence_kit::{
    ColumnDeclaration, IndexDeclaration, Migration, SchemaDeclaration, SchemaOperation,
    TableDeclaration, TypedValue,
};

impl CorpusIndexStateStore {
    /// Checkpoint schema — v4 drops `composition_policy`, v3 added it, v2
    /// added `operational_bitmap`.
    ///
    /// Version history:
    ///   v1 — Initial layout (content_id, revision, digest, index_version,
    ///        applied_cursor, updated_at) + PK on content_id.
    ///   v2 — Bitmap adoption: adds `operational_bitmap BITMAP NOT NULL DEFAULT 0`
    ///        to corpus_index_state; creates corpus_bitmap_generation singleton.
    ///   v3 — added `composition_policy TEXT NOT NULL DEFAULT ''` (see the
    ///        `index_state_store` module doc).
    ///   v4 — drops `composition_policy`. The shared-rows partial index is
    ///        declared at v4 with no ladder step (see `with_indices` below).
    pub fn schema_declaration() -> SchemaDeclaration {
        SchemaDeclaration::new(
            "CorpusKitIndexState",
            4,
            vec![
                TableDeclaration::new(
                    "corpus_index_state",
                    vec![
                        ColumnDeclaration::text("content_id"),
                        ColumnDeclaration::int("revision"),
                        ColumnDeclaration::text("digest"),
                        ColumnDeclaration::int("index_version"),
                        ColumnDeclaration::text("applied_cursor").nullable(),
                        ColumnDeclaration::timestamp("updated_at"),
                        // Per-row state cache bitmap. Layout in index_state_operational.rs.
                        ColumnDeclaration::bitmap("operational_bitmap"),
                    ],
                    vec!["content_id".to_string()],
                ),
                // Singleton table for the global basis-generation counter (0–15).
                TableDeclaration::new(
                    "corpus_bitmap_generation",
                    vec![
                        ColumnDeclaration::int("singleton_id"),
                        ColumnDeclaration::int("basis_generation")
                            .with_default(TypedValue::Int(0)),
                    ],
                    vec!["singleton_id".to_string()],
                ),
            ],
        )
        // Partial index for the release sweep (`shared_rows_retained_content_ids`).
        // It carries no ladder step, so the kit version stays 4: persistence_kit
        // creates declared indices IF NOT EXISTS on every open and migrate, after the
        // ladder, so a populated estate at version 4 gets the index on its next open.
        // There is no `mootx01 upgrade` step for it.
        // On a v1 estate the ladder adds `operational_bitmap` before this index is
        // built, so the predicate resolves on SQLite and PostgreSQL alike.
        // `tests/integration/shared_rows_retained_index_tests.rs` T6 pins the SQLite open; PostgreSQL
        // ordering is pinned by persistence_kit's estate-reopen tests.
        .with_indices(vec![IndexDeclaration::new(
            "idx_corpus_index_state_shared_rows_retained",
            "corpus_index_state",
            vec!["content_id".to_string()],
        )
        .with_predicate(shared_rows_retained_predicate())])
        .with_migrations(vec![
        Migration {
            from_version: 1,
            to_version: 2,
            operations: vec![
                SchemaOperation::AddColumn {
                    table: "corpus_index_state".to_string(),
                    column: ColumnDeclaration::bitmap("operational_bitmap"),
                },
                SchemaOperation::CreateTable(TableDeclaration::new(
                    "corpus_bitmap_generation",
                    vec![
                        ColumnDeclaration::int("singleton_id"),
                        ColumnDeclaration::int("basis_generation")
                            .with_default(TypedValue::Int(0)),
                    ],
                    vec!["singleton_id".to_string()],
                )),
            ],
        },
        Migration {
            from_version: 2,
            to_version: 3,
            operations: vec![SchemaOperation::AddColumn {
                table: "corpus_index_state".to_string(),
                // The composition_policy column (see the `index_state_store` module doc); the
                // ladder step stays so a v2 estate walks the same ladder a v3
                // estate did. PersistenceKit AddColumn is idempotent.
                column: ColumnDeclaration::text("composition_policy")
                    .with_default(TypedValue::Text(String::new())),
            }],
        },
        Migration {
            from_version: 3,
            to_version: 4,
            // Drop it again. PersistenceKit DropColumn is idempotent, so a
            // fresh estate (created at v4, ladder replayed from 0) and a
            // capsule re-run both pass through this step without error.
            operations: vec![SchemaOperation::DropColumn {
                table: "corpus_index_state".to_string(),
                column_name: "composition_policy".to_string(),
            }],
        },
        ])
    }
}
