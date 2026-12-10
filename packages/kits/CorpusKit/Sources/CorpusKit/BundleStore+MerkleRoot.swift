import Foundation
import IntellectusLib
import SubstrateTypes
import SubstrateLib
import SubstrateKernel
import PersistenceKit

extension BundleStore {

    // MARK: - Per-corpus Merkle root

    /// Recompute the Merkle root for one corpus (source_id) from
    /// the content_hashes of its chunks. Stores the result in the
    /// `corpus_metadata` table via upsert.
    ///
    /// Scrubbed rows (`content_hash` NULL and `text` "", what an expunge
    /// leaves) are skipped: a destroyed chunk has no leaf. When no unscrubbed
    /// row remains, `merkle_root` is stored NULL: a fully erased source has no
    /// root, on every device and after every reopen. For a chunk with no stored
    /// content_hash and non-empty text (pre-v3 data), a leaf hash is computed
    /// on demand from the chunk text. The rollup is called after every insert
    /// batch and every scrub for each affected source_id, mirroring LocusKit's
    /// room-level rollup pattern.
    /// `rowStore` is the insert's row store (a transaction block's, so the
    /// chunks it just wrote are visible); nil = the storage's own.
    func rollupCorpusMerkleRoot(sourceID: String, in rowStore: (any RowStore)? = nil) async throws {
        try await Self.rollupCorpusMerkleRoot(sourceID: sourceID, rows: rowStore ?? storage.rowStore)
    }

    /// The rollup on `rows`; see the instance form for the rule.
    static func rollupCorpusMerkleRoot(sourceID: String, rows store: any RowStore) async throws {
        let rows = try await store.query(
            table: "chunks",
            where: .eq(Column(table: "chunks", name: "source_id"), .text(sourceID)),
            orderBy: [],
            limit: nil,
            offset: nil
        )

        var childHashes: [(UUID, ContentHash)] = []
        for row in rows {
            guard let chunkId = Self.decodeRowUUID(row["id"]) else { continue }
            let contentHash: ContentHash
            let text: String
            if case .text(let t) = row["text"] ?? .null {
                text = t
            } else {
                text = ""
            }

            if case .blob(let data) = row["content_hash"], data.count == 32 {
                contentHash = ContentHash(bytes: Array(data))
            } else if Self.isNullValue(row["content_hash"]) && text.isEmpty {
                // Scrubbed by an expunge (local or a peer's): no leaf.
                continue
            } else {
                // No stored hash (pre-v3 row) — compute on-demand.
                contentHash = MerkleHash.leaf(
                    drawerId: chunkId,
                    content: Array(text.utf8),
                    vectors: []
                )
            }
            childHashes.append((chunkId, contentHash))
        }

        let rootValue: TypedValue = childHashes.isEmpty
            ? .null
            : .blob(Data(MerkleHash.interior(childHashes: childHashes).bytes))
        _ = try await store.upsert(
            table: "corpus_metadata",
            values: [
                "source_id": .text(sourceID),
                "merkle_root": rootValue
            ],
            conflictColumns: ["source_id"]
        )
    }

    /// Returns the current per-corpus Merkle root for the given source.
    /// Returns `MerkleRoot.empty` if the corpus has no metadata row yet.
    public func corpusMerkleRoot(for sourceID: String) async throws -> MerkleRoot {
        let rows = try await storage.rowStore.query(
            table: "corpus_metadata",
            where: .eq(Column(table: "corpus_metadata", name: "source_id"), .text(sourceID)),
            orderBy: [],
            limit: 1,
            offset: nil
        )
        guard let row = rows.first,
              case .blob(let data) = row["merkle_root"],
              data.count == 32 else {
            return MerkleRoot.empty
        }
        return MerkleRoot(bytes: Array(data))
    }

    /// Returns the estate-level corpus Merkle root — the interior hash
    /// over all per-corpus roots. Returns `MerkleRoot.empty` when no
    /// corpora exist.
    public func globalCorpusMerkleRoot() async throws -> MerkleRoot {
        let rows = try await storage.rowStore.query(
            table: "corpus_metadata",
            where: nil,
            orderBy: [],
            limit: nil,
            offset: nil
        )
        var childHashes: [(UUID, ContentHash)] = []
        for row in rows {
            guard case .text(let sourceID) = row["source_id"] ?? .null else { continue }
            let corpusId = Self.corpusUUID(for: sourceID)
            let rootBytes: [UInt8]
            if case .blob(let data) = row["merkle_root"], data.count == 32 {
                rootBytes = Array(data)
            } else {
                rootBytes = MerkleRoot.empty.bytes
            }
            childHashes.append((corpusId, ContentHash(bytes: rootBytes)))
        }
        return MerkleHash.interior(childHashes: childHashes)
    }

    // MARK: - Merkle root recomputation

    /// Recompute per-corpus Merkle roots from existing chunks on every `Corpus.init`.
    ///
    /// Covers stores whose `corpus_metadata` roots are missing. The operation is
    /// idempotent: each root is upserted even when its row already exists. Every
    /// call scans the chunks and recomputes the roots; it performs no schema upgrade.
    func recomputeAllCorpusMerkleRoots() async throws {
        // Include every chunk source, even one without a corpus_metadata row.
        let sourceIDs = try await allSourceIDs()
        for sourceID in sourceIDs {
            // rollupCorpusMerkleRoot is idempotent: upsert on conflict.
            try await rollupCorpusMerkleRoot(sourceID: sourceID)
        }
    }
}
