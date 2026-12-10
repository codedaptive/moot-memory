// schema_declaration.rs: `BundleStore::schema_declaration`.

use super::BundleStore;
use persistence_kit::{ColumnDeclaration, IndexDeclaration, Migration, SchemaDeclaration, TableDeclaration};

impl BundleStore {
    /// Schema declaration consumed by `Storage::open`.
    pub fn schema_declaration() -> SchemaDeclaration {
        // The schema has a nullable JSON `ext` slot, nullable `content_hash`
        // and hash-on-write via HashingRowStore. It holds the three full-width HLC columns
        // (`physical_time`, `logical_count`, `node_id`) and idx_chunks_hlc on those columns
        // followed by `id`. They are the ordering, paging and clock-seed key: packed `hlc`
        // keeps only 40 physical-time bits and remains only the de-duplication value.
        // Version 4 belongs to GeniusLocusKit's retired "CorpusKit" layout, with chunks
        // dropped; that meaning never changes (R-322 item 1).
        // The empty 0->5 base hop makes every stored 1-4 a ladder hole: open refuses an
        // empty or populated older ledger before DDL and converts nothing (R-287 item 1).
        // A populated v3 store reaches v5 only through mootx01 upgrade (S-303, R-322 item 4).
        SchemaDeclaration::new(
            "CorpusKit",
            5,
            vec![TableDeclaration::new(
                "chunks",
                vec![
                    ColumnDeclaration::uuid("id"),
                    ColumnDeclaration::text("source_id"),
                    ColumnDeclaration::int("start_offset"),
                    ColumnDeclaration::int("length"),
                    ColumnDeclaration::text("text"),
                    ColumnDeclaration::hlc("hlc"),
                    ColumnDeclaration::int("physical_time"),
                    ColumnDeclaration::int("logical_count"),
                    ColumnDeclaration::int("node_id"),
                    ColumnDeclaration::json("metadata"),
                    ColumnDeclaration::timestamp("created_at"),
                    // nullable entity ext slots forward-compat slot (v2). Nullable JSON; distinct
                    // from `metadata`. 1.0 omits it on insert and never reads it.
                    ColumnDeclaration::json("ext").nullable(),
                    // v3: SHA-256 content hash computed by
                    // HashingRowStore on write via MerkleHash::leaf.
                    // Nullable when a row has no content hash.
                    ColumnDeclaration::blob("content_hash").nullable(),
                ],
                vec!["id".to_string()],
            )
            // Not append-only: the expunge scrub clears `text` and `content_hash` in place.
            // The idempotent insert path is unaffected — duplicate-key rejection
            // happens at the primary-key constraint level, not via triggers.
            .hashable(),
            // Per-corpus Merkle root: MerkleHash::interior over the
            // content_hashes of all chunks sharing a source_id.
            // Updated incrementally after each insert batch.
            TableDeclaration::new(
                "corpus_metadata",
                vec![
                    ColumnDeclaration::text("source_id"),
                    // MerkleRoot bytes (32-byte SHA-256). NULL until the
                    // first rollup computes it.
                    ColumnDeclaration::blob("merkle_root").nullable(),
                ],
                vec!["source_id".to_string()],
            )],
        )
        .with_indices(vec![
            IndexDeclaration::new("idx_chunks_source", "chunks", vec!["source_id".to_string()]),
            // The full-width stamp key, with `id` as the final tiebreak: every ordered and paged
            // read uses `hlc_order`, which names these columns in this order.
            IndexDeclaration::new(
                "idx_chunks_hlc",
                "chunks",
                vec![
                    "physical_time".to_string(),
                    "logical_count".to_string(),
                    "node_id".to_string(),
                    "id".to_string(),
                ],
            ),
        ])
        .with_migrations(vec![Migration {
            from_version: 0,
            to_version: 5,
            operations: vec![],
        }])
    }
}
