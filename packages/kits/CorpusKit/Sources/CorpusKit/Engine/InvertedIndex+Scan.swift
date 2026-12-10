// InvertedIndex+Scan.swift
//
// Exact DAAT scans of `InvertedIndex`: the exhaustive oracle and the
// scope-first top-k.

extension InvertedIndex {

    /// Exhaustive DAAT full-scan for conformance gating.
    ///
    /// Scores every item that appears in at least one query term's posting list.
    /// Returns top-k by score DESC, item_id ASC. This is the reference oracle
    /// that WAND and BMW must reproduce exactly. Used in tests, not production.
    public func exhaustiveScan(
        query: [(termID: UInt32, queryWeight: Int32)],
        k: Int
    ) -> [SparseHit] {
        guard k > 0, !query.isEmpty else { return [] }

        var scores = [ItemOrdinal: Int64]()
        for (termID, qw) in query {
            guard let posts = sortedPostings[termID] else { continue }
            for posting in posts {
                let contribution = Int64(qw) * Int64(posting.impact)
                scores[posting.ordinal, default: 0] += contribution
            }
        }
        return rankedScores(scores, k: k)
    }

    /// Top-k over the items a caller admits, scored exactly (DAAT over the
    /// query terms' posting lists), item_id ascending on ties — the same order
    /// `exhaustiveScan` produces, restricted by `isAllowed`.
    ///
    /// This is the scope-first lexical read: a wing-scoped recall must rank
    /// the wing's own items, not filter the estate-wide top-k afterwards (a
    /// generic query's 1,000 best items across 20,000 tiny wings leave the
    /// wanted wing with nothing). WAND and BMW prune on estate-wide upper
    /// bounds and cannot honour a per-item admission, so the scoped read is
    /// the exact scan; a scope is small by construction and the cost is the
    /// posting walk, which the pruned algorithms pay too in their worst case.
    ///
    public func scopedTopK(
        query: [(termID: UInt32, queryWeight: Int32)],
        k: Int,
        isAllowed: (String) -> Bool
    ) -> [SparseHit] {
        guard k > 0, !query.isEmpty else { return [] }
        var scores = [ItemOrdinal: Int64]()
        for (termID, qw) in query {
            guard let posts = sortedPostings[termID] else { continue }
            // The admission predicate speaks item ids; map at the boundary.
            for posting in posts where isAllowed(itemIDs[Int(posting.ordinal)]) {
                scores[posting.ordinal, default: 0] += Int64(qw) * Int64(posting.impact)
            }
        }
        return rankedScores(scores, k: k)
    }

    /// Top-k of scored ordinals: score DESC, then ordinal ASC (= item_id ASC),
    /// mapped back to item ids.
    private func rankedScores(_ scores: [ItemOrdinal: Int64], k: Int) -> [SparseHit] {
        guard !scores.isEmpty else { return [] }
        var sorted = scores.sorted {
            if $0.value != $1.value { return $0.value > $1.value }
            return $0.key < $1.key
        }
        if sorted.count > k { sorted.removeLast(sorted.count - k) }
        return sorted.map {
            SparseHit(itemID: itemIDs[Int($0.key)], impact: Float($0.value) / Float(invertedIndexQuantScale))
        }
    }
}
