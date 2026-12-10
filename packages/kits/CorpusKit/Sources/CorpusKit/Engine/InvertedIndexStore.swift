// InvertedIndexStore.swift
//
// Persistence for the weighted impact inverted index in the estate storage
// (any PersistenceKit backend).
//
// Persists the weighted impact inverted index in the estate tables, so it is
// not rebuilt from scratch at each startup at scale (architecture spec §4.4; SPEC I-23).
//
// Tables (in the InvertedIndexStore schema):
//   iix_termfreqs  — (term TEXT, item_id TEXT, freq INTEGER) composite PK
//   iix_doclens    — (item_id TEXT PK, length INTEGER)
//
// The posting rows themselves (with quantized impacts) are derived
// at query time from the term-frequency table plus BM25 parameters;
// they are NOT stored separately. This keeps the persistence layer
// separate from the impact quantization policy: changing k1/b/scale
// does not require a migration of the posting layer, only a rebuild
// of the in-memory InvertedIndex.
//
// All dates are TEXT (ISO8601). No Bool stored columns.
// Actor boundary serializes all mutations.

import Foundation
import PersistenceKit

// MARK: - InvertedIndexStore

/// Actor-wrapped persistence for the inverted index, through the estate `Storage`.
///
/// Persists term frequencies and document lengths. Rebuilds the
/// BM25-weighted `InvertedIndex` on demand (cached between mutations).
///
/// Lifecycle:
/// 1. `init(storage:)` — create with an already-opened Storage backend.
/// 2. `open()` — load the RAM mirror or verify table access, depending on residency.
/// 3. `index(itemID:tokens:into:)` — add/update a document's terms.
/// 4. `invalidate()` — drop cached state after a joined indexing transaction ends,
///    whether committed or rolled back.
/// 5. `remove(itemID:)` — remove a document.
/// 6. `buildIndex(parameters:)` — produce an InvertedIndex + term mapping.
/// 7. `topK(queryTerms:k:parameters:algorithm:)` — convenience retrieve.
///
/// Thread-safety: all mutations are serialized by the actor.
public actor InvertedIndexStore {

    // MARK: - Schema declaration (public for migration callers)

    /// Schema declaration for the inverted index estate tables.
    ///
    /// Callers migrate storage with `storage.migrate(to: InvertedIndexStore.schemaDeclaration)`,
    /// then construct `InvertedIndexStore(storage:)` and call `open()`.
    public static let schemaDeclaration = SchemaDeclaration(
        kitID: "InvertedIndexStore",
        version: 1,
        tables: [
            TableDeclaration(
                name: "iix_termfreqs",
                columns: [
                    .text("term"),
                    .text("item_id"),
                    .int("freq")
                ],
                primaryKey: ["term", "item_id"]
            ),
            TableDeclaration(
                name: "iix_doclens",
                columns: [
                    .text("item_id"),
                    .int("length")
                ],
                primaryKey: ["item_id"]
            )
        ],
        indices: [
            IndexDeclaration(
                name: "idx_iix_tf_item",
                table: "iix_termfreqs",
                columns: ["item_id"]
            )
        ]
    )

    // MARK: - Dependencies

    let storage: any Storage

    /// Under `.ramResident` (default), `open()` loads term frequencies and
    /// document lengths into RAM. They stay until `invalidate()`, `foldPostings`,
    /// `remove` or `deleteAll` drops them; subsequent builds load from the durable
    /// tables. Under `.diskBacked`, builds always load transient dictionaries.
    var ramTermFreqs: BM25Weighting.TermFreqTable?
    var ramDocLengths: [String: Int]?

    // MARK: - Cached index

    /// Last-built (index, termMapping), served by `buildIndex(parameters:)`
    /// while `isDirty` is false. Under `.diskBacked` residency, term frequencies
    /// and document lengths are NOT held in RAM between builds: `buildIndex` loads
    /// them from storage into transient locals, builds the index, and discards them,
    /// which avoids ~580MB of heap dictionaries on a 50K-memory estate. Under the
    /// default `.ramResident` residency, `open()` loads `ramTermFreqs` and
    /// `ramDocLengths`; they stay resident until `invalidate()`, `foldPostings`,
    /// `remove` or `deleteAll` drops them, after which `buildIndex` loads from
    /// the durable tables. The built `InvertedIndex` (impact-quantized postings,
    /// ~120MB) is reusable in either mode only while the store is clean.
    var cachedPair: (index: InvertedIndex, termMapping: [String: UInt32])? = nil
    /// True when `cachedPair` may not match the durable iix_* tables.
    /// Starts `true` — there is nothing to serve until the first build.
    /// Set by `invalidate` and every mutating call (`index`, `foldPostings`,
    /// `remove`, `deleteAll`); cleared only inside `buildIndex(parameters:)`
    /// once a fresh pair has been built.
    var isDirty: Bool = true

    /// Monotonic counter bumped on every mutation (via `markDirty()`). Because
    /// this actor is reentrant at `await` points, a mutation can land while
    /// `buildIndex` is suspended loading from SQLite; `buildIndex` snapshots
    /// this before its awaits and only publishes/clears the cache if the value
    /// is unchanged on resume — otherwise its snapshot is stale and it must not
    /// mark the cache clean. Without this, an interleaved `remove` could be
    /// overwritten by `isDirty = false`, caching removed-but-not-expunged
    /// postings until the next unrelated write.
    var dirtyGeneration: Int = 0

    // MARK: - Init

    /// Create an InvertedIndexStore. Requires a `Storage` backend opened
    /// with a schema that includes `InvertedIndexStore.schemaDeclaration`.
    ///
    /// - Parameter storage: already-opened Storage backend.
    public init(storage: any Storage) {
        self.storage = storage
    }
}
