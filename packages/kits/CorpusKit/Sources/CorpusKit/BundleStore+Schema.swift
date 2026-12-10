// Schema v5 (chunks table, one row per chunk; corpus_metadata holds Merkle roots):
//   chunks (
//     id           UUID PRIMARY KEY,
//     source_id    TEXT NOT NULL,
//     start_offset INT NOT NULL,
//     length       INT NOT NULL,
//     text         TEXT NOT NULL,
//     hlc          HLC NOT NULL,       -- packed, de-duplication only
//     physical_time INT NOT NULL,      -- the HLC at full width: ordering key
//     logical_count INT NOT NULL,
//     node_id      INT NOT NULL,
//     metadata     JSON NOT NULL,
//     created_at   TIMESTAMP NOT NULL,
//     ext          JSON,              -- v2: forward-compat slot
//     content_hash BLOB               -- v3: SHA-256 via MerkleHash.leaf
//   )
//
// Indices on (source_id) for "give me everything from this doc"
// and on (physical_time, logical_count, node_id, id) for stamp-ordered iteration.

import Foundation
import IntellectusLib
import SubstrateTypes
import SubstrateLib
import SubstrateKernel
import PersistenceKit

extension BundleStore {

    /// Schema v5 declaration consumed by Storage.open(schema:).
    ///
    /// The schema includes a nullable `.json` `ext` slot, a nullable `content_hash`
    /// BLOB, hashable chunks and per-corpus Merkle roots in `corpus_metadata`.
    ///
    /// `physical_time`, `logical_count` and `node_id` hold the chunk's HLC at full
    /// width. `idx_chunks_hlc` indexes (physical_time, logical_count, node_id, id)
    /// for ordering, paging and clock seeding. The packed `hlc` keeps only 40 bits
    /// of physical time, so it is a de-duplication value, never an ordering key.
    ///
    /// Version 4 belongs to GeniusLocusKit's retired layout of kit "CorpusKit",
    /// with `chunks` dropped; its meaning never changes (R-322 item 1). The single
    /// empty 0→5 base hop makes every stored version 1–4 a ladder hole: opening
    /// refuses it, empty or populated, and converts nothing (R-287 item 1).
    /// A populated v3 standalone store reaches 5 only through `mootx01 upgrade`
    /// (S-303, R-322 item 4).
    public static let schemaDeclaration = SchemaDeclaration(
        kitID: "CorpusKit",
        version: 5,
        tables: [
            TableDeclaration(
                name: "chunks",
                columns: [
                    .uuid("id"),
                    .text("source_id", nullable: false),
                    .int("start_offset", nullable: false),
                    .int("length", nullable: false),
                    .text("text", nullable: false),
                    ColumnDeclaration(name: "hlc", type: .hlc, nullable: false),
                    .int("physical_time", nullable: false),
                    .int("logical_count", nullable: false),
                    .int("node_id", nullable: false),
                    .json("metadata", nullable: false),
                    .timestamp("created_at", nullable: false),
                    // nullable entity ext slots forward-compat slot (v2). Nullable JSON; distinct
                    // from `metadata`. 1.0 omits it on insert and never reads it.
                    .json("ext", nullable: true),
                    // v3: SHA-256 content hash computed by
                    // HashingRowStore on write via MerkleHash.leaf.
                    // Nullable for backward compat with pre-v3 rows.
                    .blob("content_hash", nullable: true)
                ],
                primaryKey: ["id"],
                appendOnly: false,
                hashable: true
            ),
            // Per-corpus Merkle root: MerkleHash.interior over the
            // content_hashes of the unscrubbed chunks sharing a source_id.
            // Updated after each insert batch and each scrub.
            TableDeclaration(
                name: "corpus_metadata",
                columns: [
                    .text("source_id", nullable: false),
                    // MerkleRoot bytes (32-byte SHA-256). NULL when every
                    // chunk of the source is scrubbed (an erased source has
                    // no root).
                    .blob("merkle_root", nullable: true)
                ],
                primaryKey: ["source_id"]
            )
        ],
        indices: [
            IndexDeclaration(
                name: "idx_chunks_source",
                table: "chunks",
                columns: ["source_id"]
            ),
            // The full-width stamp key with `id` as the final tiebreak: every ordered
            // and paged read uses `hlcOrder`, which names these columns in this order.
            IndexDeclaration(
                name: "idx_chunks_hlc",
                table: "chunks",
                columns: ["physical_time", "logical_count", "node_id", "id"]
            )
        ],
        migrations: [Migration(fromVersion: 0, toVersion: 5, operations: [])]
    )
}
