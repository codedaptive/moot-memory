// v2 (bitmap adoption): adds `operational_bitmap BITMAP NOT NULL DEFAULT 0`
// for the per-row state cache (removed, has_dense_text, lexically_indexed,
// coverage_mask, basis_generation). Also creates the `corpus_bitmap_generation`
// singleton table for the global basis-generation counter. See
// CorpusIndexStateOperational.swift and CorpusKit/docs/BITMAP_LAYOUT.md for
// the full bit layout and registry.

import PersistenceKit

extension CorpusIndexStateStore {

    /// The release sweep's predicate: a tombstone with the removed bit (bit 0) AND
    /// the shared-rows-retained bit (bit 16) both set. The partial index
    /// `idx_corpus_index_state_shared_rows_retained` is declared with this same
    /// value, and the sweep queries with it. The two must stay one value: SQLite
    /// plans a partial index only against WHERE terms that match the index's own
    /// terms, so a sweep spelled as two ANDed terms would not use the index.
    /// Internal so the tests can compile the exact predicate the sweep runs.
    static let sharedRowsRetainedPredicate: StoragePredicate = .bitmaskAll(
        Column(table: "corpus_index_state", name: "operational_bitmap"),
        mask: indexBitRemoved | indexBitSharedRowsRetained)

    /// Checkpoint schema — v4 drops `composition_policy`.
    ///
    /// Version history:
    ///   v1 — Initial layout: (content_id, revision, digest, index_version,
    ///        applied_cursor, updated_at) + PK on content_id.
    ///   v2 — Bitmap adoption: adds `operational_bitmap BITMAP NOT NULL DEFAULT 0`
    ///        to corpus_index_state; creates corpus_bitmap_generation singleton
    ///        for the global basis-generation counter.
    ///   v3 — added `composition_policy TEXT NOT NULL DEFAULT ''` to
    ///        corpus_index_state: the index composition policy id, a knob that
    ///        retired when every id came to compose the same document.
    ///   v4 — drops `composition_policy`. Populated estates reach v4 only
    ///        through the GLK 1.5 → 1.6 migration capsule, which `mootx01
    ///        upgrade` runs (the composite estate declarations carry no
    ///        migrations); a fresh estate is created without the column.
    ///   The shared-rows index (`idx_corpus_index_state_shared_rows_retained`,
    ///        the partial index behind the release sweep) arrives with no ladder
    ///        step. Declared indices are created `IF NOT EXISTS` on every open and
    ///        migrate, after the ladder and the version stamp, so a populated estate
    ///        gets the index on its next open, with no row change and no
    ///        `mootx01 upgrade` step. On a v1 estate the ladder adds
    ///        `operational_bitmap` before the index is built, so the predicate
    ///        resolves on SQLite and PostgreSQL alike (PersistenceKit SPEC I-7).
    ///        SQLite is pinned by SharedRowsRetainedIndexTests T8; PostgreSQL
    ///        ordering is pinned by PersistenceKit's PostgreSQL estate-reopen tests.
    public static let schemaDeclaration = SchemaDeclaration(
        kitID: "CorpusKitIndexState",
        version: 4,
        tables: [
            TableDeclaration(
                name: "corpus_index_state",
                columns: [
                    .text("content_id", nullable: false),
                    .int("revision", nullable: false),
                    .text("digest", nullable: false),
                    .int("index_version", nullable: false),
                    .text("applied_cursor", nullable: true),
                    .timestamp("updated_at", nullable: false),
                    // Operational bitmap: per-row state cache. Layout in
                    // CorpusIndexStateOperational.swift. Default 0 = no bits set.
                    // The engine sets bits at write time; the store stores them.
                    .bitmap("operational_bitmap", default: 0)
                ],
                primaryKey: ["content_id"]
            ),
            // Singleton table for the global basis-generation counter (4-bit
            // field, values 0–15). One row with singleton_id=1. Created in
            // v2 migration alongside the operational_bitmap column.
            TableDeclaration(
                name: "corpus_bitmap_generation",
                columns: [
                    // Singleton sentinel — always 1.
                    .int("singleton_id", nullable: false),
                    // Global counter; incremented each basis retrain. Wraps at
                    // 16 (4-bit field in the content rows); a full-sweep clears
                    // all coverage bits on wraparound.
                    ColumnDeclaration(
                        name: "basis_generation",
                        type: .int, nullable: false,
                        defaultValue: .int(0))
                ],
                primaryKey: ["singleton_id"]
            )
        ],
        // Created on every open, after the ladder runs (see the version history).
        indices: [
            // Partial index behind the release sweep. Its predicate is the sweep's own
            // value, so the index and the query cannot drift apart.
            IndexDeclaration(
                name: "idx_corpus_index_state_shared_rows_retained",
                table: "corpus_index_state",
                columns: ["content_id"],
                predicate: sharedRowsRetainedPredicate)
        ],
        migrations: [
            // v1 → v2: add operational_bitmap column; create generation singleton table.
            Migration(fromVersion: 1, toVersion: 2, operations: [
                .addColumn(
                    table: "corpus_index_state",
                    column: .bitmap("operational_bitmap", default: 0)),
                .createTable(
                    TableDeclaration(
                        name: "corpus_bitmap_generation",
                        columns: [
                            .int("singleton_id", nullable: false),
                            ColumnDeclaration(
                                name: "basis_generation",
                                type: .int, nullable: false,
                                defaultValue: .int(0))
                        ],
                        primaryKey: ["singleton_id"]))
            ]),
            // v2 → v3: the composition_policy column (see the version history
            // above); the step stays so a v2 estate walks the same ladder a
            // v3 estate did. PersistenceKit addColumn is idempotent.
            Migration(fromVersion: 2, toVersion: 3, operations: [
                .addColumn(
                    table: "corpus_index_state",
                    column: ColumnDeclaration(
                        name: "composition_policy",
                        type: .text, nullable: false,
                        defaultValue: .text("")))
            ]),
            // v3 → v4: drop it again. PersistenceKit dropColumn is idempotent,
            // so a fresh estate (created at v4, ladder replayed from 0) and a
            // capsule re-run both pass through this step without error.
            Migration(fromVersion: 3, toVersion: 4, operations: [
                .dropColumn(table: "corpus_index_state", columnName: "composition_policy")
            ])
        ]
    )
}
