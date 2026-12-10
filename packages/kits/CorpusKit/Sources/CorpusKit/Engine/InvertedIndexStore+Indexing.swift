// InvertedIndexStore+Indexing.swift
//
// Indexing one document's terms into the durable tables and the RAM mirror.

import Foundation
import PersistenceKit

extension InvertedIndexStore {

    // MARK: - Document indexing

    /// Index a document's tokenized terms.
    ///
    /// Re-indexing an existing item replaces all its term frequencies: its
    /// `iix_termfreqs` and `iix_doclens` rows are deleted and the new ones
    /// inserted on one row store. With no `rowStore` that is a transaction of
    /// its own, so the replacement commits or rolls back as one unit; with a
    /// transaction's row store it commits or rolls back with that transaction.
    /// A caller passing a transaction's row store must call `invalidate()` after
    /// that transaction ends, on both commit and rollback, so a build during the
    /// transaction and the pre-commit RAM mirror are not served afterwards.
    /// An empty `tokens` leaves the item with no rows.
    ///
    /// - Parameters:
    ///   - itemID: stable item identifier (chunk UUID string or any unique string).
    ///   - tokens: tokenized keyword terms using the same vocabulary as query time.
    ///     Only each term's frequency and the document's length are stored.
    ///   - rowStore: destination for the durable writes. Pass a transaction's
    ///     `txn.rowStore` to batch many index() calls into the caller's ONE
    ///     commit; every commit is an fsync, so a commit per document is a
    ///     commit per record on a bulk drain. nil runs this one
    ///     document's delete and inserts in a transaction of its own on the
    ///     store's storage, as the Rust twin `index` does around `index_into`.
    ///     A nil caller must not already be inside a transaction block on the
    ///     same storage: SQLite refuses a nested transaction.
    public func index(
        itemID: String, tokens: [String],
        into rowStore: (any RowStore)? = nil
    ) async throws {
        // ramResident cache coherence (SECURITY): the durable delete does not
        // touch the RAM mirror, and the re-add only writes the NEW tokens, so
        // a term present in the OLD tokenization but absent from the new one
        // would linger in ramTermFreqs and still surface this item on a BM25
        // query for that stale term. The item's OLD terms are read from its
        // durable rows (an indexed lookup on item_id) before the delete and
        // purged from the mirror one by one below: the purge costs the item's
        // own term count, not the vocabulary's. (Scanning every mirrored term
        // per call made a whole-estate re-index quadratic.)
        let readOldTerms = ramTermFreqs != nil

        var tf = [String: Int]()
        for t in tokens { tf[t, default: 0] += 1 }
        let docLen = tokens.count

        let oldTerms: [String]
        if let rowStore {
            oldTerms = try await Self.replaceDurableRows(
                itemID: itemID, tf: tf, docLen: docLen,
                readOldTerms: readOldTerms, rows: rowStore)
        } else {
            let termFreqs = tf
            oldTerms = try await storage.transaction(isolation: .serializable) { txn in
                try await Self.replaceDurableRows(
                    itemID: itemID, tf: termFreqs, docLen: docLen,
                    readOldTerms: readOldTerms, rows: txn.rowStore)
            }
        }

        // Maintain the RAM mirror once the durable writes have succeeded (on
        // the nil path, once they have committed): drop the item's old terms,
        // then add its new ones.
        if readOldTerms, ramTermFreqs != nil {
            for term in oldTerms {
                ramTermFreqs?[term]?.removeValue(forKey: itemID)
                if ramTermFreqs?[term]?.isEmpty == true { ramTermFreqs?.removeValue(forKey: term) }
            }
            ramDocLengths?.removeValue(forKey: itemID)
            if !tf.isEmpty {
                for (term, freq) in tf {
                    ramTermFreqs?[term, default: [:]][itemID] = freq
                }
                ramDocLengths?[itemID] = docLen
            }
        }
        markDirty()
    }

    /// Replace one item's durable postings on `rows`: read its current terms
    /// (when `readOldTerms`), delete its `iix_termfreqs` and `iix_doclens`
    /// rows, then insert one `iix_termfreqs` row per term of `tf` and one
    /// `iix_doclens` row. An empty `tf` writes nothing after the delete.
    /// Returns the terms the item held before the delete (empty unless
    /// `readOldTerms`). Touches no actor state, so a transaction block that
    /// runs off this actor can call it.
    private static func replaceDurableRows(
        itemID: String, tf: [String: Int], docLen: Int,
        readOldTerms: Bool, rows: any RowStore
    ) async throws -> [String] {
        var oldTerms: [String] = []
        if readOldTerms {
            let oldRows = try await rows.query(
                table: "iix_termfreqs",
                where: .eq(Column(table: "iix_termfreqs", name: "item_id"), .text(itemID)),
                orderBy: [], limit: nil, offset: nil)
            for row in oldRows {
                guard case .text(let term) = row["term"] else { continue }
                oldTerms.append(term)
            }
        }
        // Remove existing state for this item (idempotent re-index).
        try await deleteRows(itemID: itemID, rows: rows)

        guard !tf.isEmpty else { return oldTerms }

        // Plain inserts, as in the Rust twin `index_into`: the delete above
        // removed every iix_termfreqs and iix_doclens row for this item on the
        // same row store, and `tf` holds each term once, so no insert can
        // collide. An upsert would add a conflict pre-read per term, which
        // InMemory answers from the `term` column index: a common term walks
        // every earlier posting for it, quadratic over a whole-estate import.
        for (term, freq) in tf {
            _ = try await rows.insert(
                table: "iix_termfreqs",
                values: [
                    "term": .text(term),
                    "item_id": .text(itemID),
                    "freq": .int(Int64(freq))
                ]
            )
        }
        // Persist doc length (the delete above removed this item's row).
        _ = try await rows.insert(
            table: "iix_doclens",
            values: [
                "item_id": .text(itemID),
                "length": .int(Int64(docLen))
            ]
        )
        return oldTerms
    }
}
