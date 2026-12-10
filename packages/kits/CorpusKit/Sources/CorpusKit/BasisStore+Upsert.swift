// ## Why chunked storage
//
//   SQLite's SQLITE_LIMIT_LENGTH caps a single bound value at ~1 GB. A
//   large-vocabulary (≥122 k term) corpus produces a basis blob that
//   approaches or exceeds this cap. Binding one giant blob to
//   sqlite3_bind_blob therefore fails with SQLITE_TOOBIG, which surfaces
//   as `backendError("bind blob")`. Chunking splits the blob into parts
//   of at most `chunkSizeLimit` bytes before storage and reassembles them
//   on load. Part identity is carried by `part_index` (0-based), which is
//   also the third component of the composite primary key.
//
// ## Write path
//
//   `upsert` deletes all existing part rows for the provider key, then
//   inserts fresh part rows for each chunk — all within one serializable
//   transaction. This delete-then-insert pattern ensures:
//   (a) No orphaned part rows from a prior basis persist on retrain.
//   (b) The new basis becomes visible atomically (no torn read of a
//       mixed old/new basis).

import Foundation
import PersistenceKit

extension BasisStore {

    /// Insert or replace the basis for a provider key.
    ///
    /// The blob is split into chunks of at most `chunkByteLimit` bytes. All
    /// existing parts for (modelID, modelVersion) are deleted, then fresh parts
    /// are inserted — within a single serializable transaction so the basis
    /// becomes visible atomically.
    ///
    /// - Parameter row: the basis row to persist.
    public func upsert(_ row: PersistedBasis) async throws {
        let limit = chunkByteLimit
        try await storage.transaction(isolation: .serializable) { txn in
            try await BasisStore.writePartsInto(txn.rowStore, row: row, chunkByteLimit: limit)
        }
    }

    /// Transaction-scoped variant: write through the CALLER'S row store so the
    /// basis parts commit atomically with sibling writes (e.g. basis and counts committed
    /// together). The caller is responsible for
    /// transaction scoping.
    public func upsert(_ row: PersistedBasis, into rowStore: any RowStore) async throws {
        try await BasisStore.writePartsInto(rowStore, row: row, chunkByteLimit: chunkByteLimit)
    }

    // MARK: - Private helpers

    /// Delete all existing part rows for a provider key, then insert fresh parts.
    ///
    /// Extracted as a static helper so both the transaction-wrapping `upsert(_:)`
    /// and the caller-scoped `upsert(_:into:)` share the same logic without
    /// capturing `self`.
    ///
    /// - Parameters:
    ///   - rowStore: the row store to write through (transaction-scoped by caller).
    ///   - row: the basis row to persist.
    ///   - chunkByteLimit: maximum bytes per part.
    private static func writePartsInto(
        _ rowStore: any RowStore,
        row: PersistedBasis,
        chunkByteLimit: Int
    ) async throws {
        let keyPredicate = StoragePredicate.and([
            .eq(Column(table: "corpus_provider_basis", name: "model_id"), .text(row.modelID)),
            .eq(Column(table: "corpus_provider_basis", name: "model_version"), .text(row.modelVersion))
        ])

        // Delete all existing parts for this provider key before inserting the
        // new ones. This is the "upsert by replace" pattern: since the new basis
        // may have a different number of parts than the old one, a targeted
        // upsert on part_index would leave orphaned parts from the old basis.
        _ = try await rowStore.delete(table: "corpus_provider_basis", where: keyPredicate)

        // Split the basis blob into parts of at most chunkByteLimit bytes.
        // A basis that fits within the limit is stored as a single part (index 0).
        let chunks = row.basis.chunks(ofSize: chunkByteLimit)
        for (index, chunk) in chunks.enumerated() {
            // Each part carries the full metadata so that a load from any
            // contiguous prefix is unambiguous (though a load always reads all parts).
            _ = try await rowStore.insert(
                table: "corpus_provider_basis",
                values: [
                    "model_id": .text(row.modelID),
                    "model_version": .text(row.modelVersion),
                    "part_index": .int(Int64(index)),
                    "basis": .blob(chunk),
                    "trained_at": .timestamp(row.trainedAt),
                    "trained_chunk_count": .int(Int64(row.trainedChunkCount))
                ]
            )
        }
    }
}
