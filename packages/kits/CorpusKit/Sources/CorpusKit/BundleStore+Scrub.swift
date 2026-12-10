import Foundation
import IntellectusLib
import SubstrateTypes
import SubstrateLib
import SubstrateKernel
import PersistenceKit

extension BundleStore {

    // MARK: - Hard-delete erasure

    /// Scrub every chunk belonging to `sourceID`: `text` becomes "" and
    /// `content_hash` becomes NULL, then the source's Merkle root is
    /// recomputed (a fully scrubbed source's `corpus_metadata.merkle_root` is
    /// NULL; see `rollupCorpusMerkleRoot`).
    ///
    /// `content_hash` is cleared with the text because a raw hash of destroyed
    /// text confirms a guess of it (S-218 item 5, ADR-017's erasure principle).
    /// The update bypasses the `HashingRowStore` wrapper: no hash is computed
    /// for a scrubbed row. The structural rows stay (chunks are never deleted).
    ///
    /// `Corpus.expunge(sourceID:now:)` and the inbound seam use the bounded
    /// form, `scrubText(sourceID:coveredBy:)`.
    ///
    /// - Parameter sourceID: the source to scrub.
    /// - Returns: the number of chunk rows scrubbed.
    @discardableResult
    public func scrubText(sourceID: String) async throws -> Int {
        try await Self.scrub(
            where: .eq(Column(table: "chunks", name: "source_id"), .text(sourceID)),
            sourceID: sourceID, rows: storage.rowStore)
    }

    /// Scrub the chunks of `sourceID` covered by the erasure stamp `stamp`
    /// (chunk stamp at or before it, compared on (physical_time,
    /// logical_count, node_id); equal is covered), clearing `text` and
    /// `content_hash` as `scrubText(sourceID:)` does, then recompute the
    /// source's Merkle root. Chunks stamped after `stamp` are later content
    /// and keep their text (S-218 item 4). A chunk whose stamp columns cannot
    /// be read (missing, not integers, or logical count or node id outside
    /// Int32) is covered: erasure wins when coverage cannot be decided, as at
    /// the inbound seam.
    ///
    /// Runs on the storage's own row store; Rust twin `scrub_covered`.
    ///
    /// - Returns: the number of chunk rows the update matched.
    @discardableResult
    public func scrubText(sourceID: String, coveredBy stamp: HLC) async throws -> Int {
        try await Self.scrubCovered(sourceID: sourceID, coveredBy: stamp, rows: storage.rowStore)
    }

    /// The bounded scrub as part of a caller's transaction: `rowStore` is the
    /// block's row store. `Corpus.expunge(sourceID:now:)` uses it.
    @discardableResult
    func scrubText(sourceID: String, coveredBy stamp: HLC, in rowStore: any RowStore) async throws -> Int {
        try await Self.scrubCovered(sourceID: sourceID, coveredBy: stamp, rows: rowStore)
    }

    /// The bounded scrub on `rows` (shared by the `scrubText(sourceID:coveredBy:)`
    /// forms and the inbound seam, which has a row store and no `BundleStore`).
    ///
    /// Coverage is decided in Swift, not in a SQL predicate: a column compare
    /// cannot see a stamp it cannot read (SQLite keeps non-numeric text in an
    /// INT column and orders it after every integer, and a logical count past
    /// Int32 compares as a large number), and such a chunk must count as
    /// covered. The source's rows are read with their key and stamp columns,
    /// `CorpusErasureStore.fullWidthStamp` decides each (nil is covered), and
    /// the covered rows are updated by their keys as read, at most
    /// `InList.chunkSize` per statement. A key reads back typed and binds as
    /// the one encoding every chunk writer stores (local inserts and the
    /// inbound seam write the typed UUID), so each update matches the row it
    /// was read from. Rust `scrub_source_in` decides coverage the same way.
    static func scrubCovered(sourceID: String, coveredBy stamp: HLC, rows: any RowStore) async throws -> Int {
        let held = try await rows.query(
            table: "chunks",
            where: .eq(Column(table: "chunks", name: "source_id"), .text(sourceID)),
            orderBy: [], limit: nil, offset: nil,
            columns: ["id", "physical_time", "logical_count", "node_id"])
        let covered: [TypedValue] = held.compactMap { row in
            guard let id = row["id"],
                  CorpusErasureStore.fullWidthStamp(row.values).map({ $0 <= stamp }) ?? true
            else { return nil }
            return id
        }
        var scrubbed = 0
        var start = 0
        while start < covered.count {
            let part = covered[start..<min(start + InList.chunkSize, covered.count)]
            scrubbed += try await rows.update(
                table: "chunks",
                values: scrubbedColumns,
                where: .in(Column(table: "chunks", name: "id"), Array(part)))
            start += InList.chunkSize
        }
        try await rollupCorpusMerkleRoot(sourceID: sourceID, rows: rows)
        return scrubbed
    }

    /// The column values a scrub writes: empty text, NULL content hash.
    private static let scrubbedColumns: [String: TypedValue] = ["text": .text(""), "content_hash": .null]

    /// Clear `text` and `content_hash` on the `chunks` rows `predicate`
    /// matches, then recompute `sourceID`'s root, all on `rows`.
    private static func scrub(where predicate: StoragePredicate, sourceID: String,
                              rows: any RowStore) async throws -> Int {
        let scrubbed = try await rows.update(table: "chunks", values: scrubbedColumns, where: predicate)
        try await rollupCorpusMerkleRoot(sourceID: sourceID, rows: rows)
        return scrubbed
    }
}
