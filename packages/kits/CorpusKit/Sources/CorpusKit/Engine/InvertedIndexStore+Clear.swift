// InvertedIndexStore+Clear.swift
//
// Removing one document, wiping every row, and counting indexed documents.

import Foundation
import MootProductIdentity
import OSLog
import PersistenceKit

private let logger = Logger(subsystem: MootProductIdentity.Logging.subsystem, category: "CorpusKit.InvertedIndexStore")

extension InvertedIndexStore {

    /// Remove a document from the index.
    ///
    /// Deletes the item's `iix_termfreqs` and `iix_doclens` rows in one
    /// transaction of its own on the store's storage, as the Rust twin
    /// `remove` does, so both deletes commit or roll back together. The
    /// caller must not already be inside a transaction block on the same
    /// storage: SQLite refuses a nested transaction.
    ///
    /// - Parameter itemID: item to remove. An absent item deletes no rows; the
    ///   cached index and RAM mirror are still dropped.
    public func remove(itemID: String) async throws {
        try await storage.transaction(isolation: .serializable) { txn in
            try await Self.deleteRows(itemID: itemID, rows: txn.rowStore)
        }
        // Release the cached index once the deletes have committed, so
        // sensitive terms don't linger in process memory after deletion.
        cachedPair = nil
        ramTermFreqs = nil
        ramDocLengths = nil
        markDirty()
    }

    /// Delete every `iix_termfreqs` and `iix_doclens` row of `itemID` on `rows`.
    static func deleteRows(
        itemID: String, rows: any RowStore
    ) async throws {
        _ = try await rows.delete(
            table: "iix_termfreqs",
            where: .eq(Column(table: "iix_termfreqs", name: "item_id"), .text(itemID))
        )
        _ = try await rows.delete(
            table: "iix_doclens",
            where: .eq(Column(table: "iix_doclens", name: "item_id"), .text(itemID))
        )
    }

    // MARK: - Bulk clear

    /// Delete all persisted term frequencies and document lengths, and clear
    /// in-memory state. Used by `Corpus.destroyRecallIndex` to wipe the
    /// durable inverted index in one call (no per-item iteration needed).
    ///
    /// Mirrors BasisStore.deleteAll() and VectorStore.destroyAllVectors() in
    /// its semantics: the store is left empty but structurally intact (tables
    /// remain, indices remain; only rows are removed).
    ///
    /// Both tables' deletes run in one transaction of their own on the
    /// store's storage, as the Rust twin `clear_all` does, so the wipe
    /// commits or rolls back as one unit. The caller must not already be
    /// inside a transaction block on the same storage: SQLite refuses a
    /// nested transaction.
    public func deleteAll() async throws {
        // `.isTrue` is the always-match predicate — delete requires a non-optional
        // predicate (the RowStore API does not expose a nil shortcut for "delete all"),
        // so `.isTrue` is the standard pattern used across the codebase (see BasisStore.deleteAll).
        try await storage.transaction(isolation: .serializable) { txn in
            _ = try await txn.rowStore.delete(
                table: "iix_termfreqs",
                where: .isTrue
            )
            _ = try await txn.rowStore.delete(
                table: "iix_doclens",
                where: .isTrue
            )
        }
        // Release the cached index once the deletes have committed, so
        // sensitive terms don't linger.
        cachedPair = nil
        ramTermFreqs = nil
        ramDocLengths = nil
        markDirty()
        logger.info("InvertedIndexStore: deleteAll cleared all term-freq + doc-len rows")
    }

    // MARK: - Accessors

    /// Number of indexed documents. Queries the durable table directly.
    public func documentCount() async throws -> Int {
        let rows = try await storage.rowStore.query(
            table: "iix_doclens", where: nil)
        return rows.count
    }
}
