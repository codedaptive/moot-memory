// InvertedIndexStore+Invalidate.swift
//
// Marking the built index stale and dropping the cached pair and RAM mirror.

import Foundation

extension InvertedIndexStore {

    /// Mark the built cache stale. The single funnel for `isDirty = true` so the
    /// generation counter can never drift out of sync with the flag.
    func markDirty() {
        isDirty = true
        dirtyGeneration &+= 1
    }

    /// Mark the built index stale and drop the cached pair and RAM mirror.
    /// Every caller of `index(itemID:tokens:into:)` that passes a
    /// transaction's row store must call this once that transaction has ended,
    /// committed or rolled back. A build during the open transaction may read
    /// uncommitted rows (or pre-commit tables on a pooled backend), and joined
    /// indexing updates an existing RAM mirror before commit. Dropping both makes
    /// subsequent builds reload from the durable tables.
    public func invalidate() {
        markDirty()
        cachedPair = nil
        ramTermFreqs = nil
        ramDocLengths = nil
    }

    /// Mark the index dirty after an external shard merge writes to the
    /// durable iix_* tables. The durable tables are the source of truth
    /// and `buildIndex` reloads from them on the next query. The `items`
    /// parameter is accepted for API compatibility but the data is NOT
    /// copied into RAM dictionaries.
    public func foldPostings(_ items: [(itemID: String, tf: [String: Int], docLen: Int)]) {
        markDirty()
        // ramResident cache coherence (SECURITY): an external shard merge has
        // written new postings to the durable iix_* tables, but the RAM mirror
        // still holds the pre-merge maps and `buildIndex` trusts a non-nil
        // mirror over SQLite. Drop the mirror so the next buildIndex reloads
        // the merged data from disk (matches the remove()/deleteAll() pattern).
        ramTermFreqs = nil
        ramDocLengths = nil
    }
}
