// Schema (single table, one row per (modelID, modelVersion, partIndex)):
//   corpus_provider_basis (
//     model_id            TEXT NOT NULL,
//     model_version       TEXT NOT NULL,
//     part_index          INTEGER NOT NULL DEFAULT 0,  -- chunk sequence number
//     basis               BLOB NOT NULL,              -- chunk bytes
//     trained_at          TEXT NOT NULL,              -- ISO8601, never REAL
//     trained_chunk_count INTEGER NOT NULL            -- chunks the basis was trained on
//   )  PRIMARY KEY (model_id, model_version, part_index)
//
// ## Why each column
//
//   - model_id / model_version: the basis is only valid for the exact
//     provider it was trained for. A blob trained under "corpus-ri-v1"
//     must never be loaded into a provider keyed "corpus-lsa-v1" — the
//     codec magic would reject it, but keying the row by (modelID,
//     modelVersion) makes the load query unambiguous and matches the same
//     (modelID, modelVersion) tuple every vector row is keyed under.
//   - part_index: 0-based chunk sequence number. All parts for the same
//     provider key are loaded in ascending part_index order and
//     concatenated. A single-chunk basis has exactly one row at index 0.
//   - basis: one chunk of the serialized basis blob. BLOB (not TEXT) because
//     it is raw little-endian bytes; TEXT would force a lossy/avoidable
//     encoding round-trip.
//   - trained_at: WHEN the basis was last (re)trained. TEXT ISO8601 per the
//     schema invariant (human readability, string sortability, timezone
//     correctness) — NEVER REAL/Unix-timestamp. Determinism: the value is
//     the `now` the caller passed into `reindex`/`ingest`, never `Date()`.
//     Stored identically on every part row for a given provider key.
//   - trained_chunk_count: how many chunks the basis was trained on. This is the
//     staleness anchor for a growth-threshold auto-retrain. Retraining runs at first
//     ingest and on explicit reindex only. `reindex` records the current count; a
//     policy can compare it against the live chunk count to decide whether a retrain
//     is warranted. INTEGER, not a Bool flag — there are no Bool stored columns in
//     this schema (schema-invariants rule). Stored identically on every part row for
//     a given provider key.
//
// ## Schema history
//
//   v2: single-blob row; PRIMARY KEY (model_id, model_version). Added nullable ext
//       JSON column for forward-compat.
//   v3: adds part_index, which lifts the single-blob SQLite bind ceiling. ALTER TABLE
//       cannot change the primary key, so v3 keeps the two-column key.
//   v4: rebuilds the table so the primary key includes part_index.

import PersistenceKit

extension BasisStore {

    /// Additive schema declaration for the basis-persistence table.
    ///
    /// v3 adds `part_index` as the third component of the primary key, lifting the
    /// single-blob 1 GB ceiling by chunking large bases into multiple rows.
    ///
    /// v4 rebuilds the table so the 3-column primary key is in effect. `ALTER TABLE`
    /// cannot change a primary key, so an estate recorded at v3 by an ALTER-only step
    /// keeps the 2-column key until this rebuild. A migration runs only when the
    /// recorded version is below it, so every estate at v3 is rebuilt.
    public static let schemaDeclaration = SchemaDeclaration(
        kitID: "CorpusKitBasis",
        version: 4,
        tables: [
            TableDeclaration(
                name: "corpus_provider_basis",
                columns: [
                    .text("model_id", nullable: false),
                    .text("model_version", nullable: false),
                    // 0-based chunk sequence number. All rows for the same
                    // (model_id, model_version) are loaded in this order and
                    // concatenated to reconstruct the full basis blob.
                    ColumnDeclaration(name: "part_index", type: .int, nullable: false, defaultValue: .int(0)),
                    // BLOB: one chunk of the raw little-endian basis bytes.
                    .blob("basis", nullable: false),
                    // TIMESTAMP maps to TEXT ISO8601 (schema invariant) — never REAL.
                    // Stored identically on every part row for the same provider key.
                    .timestamp("trained_at", nullable: false),
                    // INTEGER staleness anchor — NOT a Bool flag.
                    // Stored identically on every part row for the same provider key.
                    .int("trained_chunk_count", nullable: false),
                    // Nullable forward-compat JSON slot (introduced in v2). 1.0 omits
                    // it on upsert and never reads it.
                    .json("ext", nullable: true)
                ],
                primaryKey: ["model_id", "model_version", "part_index"]
                // appendOnly defaults to false: a retrain replaces all parts.
            )
        ],
        indices: [],
        migrations: [
            // v2 → v3: add the part_index column (default 0 keeps existing single-blob rows
            // as part 0 of a one-part basis). ALTER TABLE cannot change the primary key; v4 does.
            Migration(
                fromVersion: 2,
                toVersion: 3,
                operations: [
                    .addColumn(
                        table: "corpus_provider_basis",
                        column: ColumnDeclaration(name: "part_index", type: .int, nullable: false, defaultValue: .int(0))
                    )
                ]
            ),
            // v3 → v4: rebuild the table so the primary key includes part_index. SQLite cannot
            // ALTER a primary key, so the only route is create-copy-drop-rename.
            //
            // The source always has the part_index column here (the v2 → v3 step adds it first),
            // so the SELECT copies each row's own part_index. Estates at v3 can hold multi-part
            // bases under the 3-column key; copying every row as part 0 would collide on the new
            // key. A single-row basis copies as part 0, which is how `load` reads it.
            Migration(
                fromVersion: 3,
                toVersion: 4,
                operations: [
                    .custom(
                        sqlite: """
                        CREATE TABLE "corpus_provider_basis__v4" (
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
                        ALTER TABLE "corpus_provider_basis__v4" RENAME TO "corpus_provider_basis";
                        """,
                        postgresql: nil
                    )
                ]
            )
        ]
    )
}
