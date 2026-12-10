// InvertedIndex+Query.swift
//
// WAND / BMW top-k entry points of `InvertedIndex` and the algorithm selector.

extension InvertedIndex {

    // MARK: - Query algorithms

    /// Algorithm selector for top-k retrieval.
    public enum Algorithm: Sendable {
        /// WAND with global max-impact upper bounds (§2.3).
        case wand
        /// Block-Max WAND with per-block tighter upper bounds (§2.7).
        case blockMaxWand
    }

    /// Exact top-k retrieval by score descending, tie-break by item_id ascending.
    ///
    /// - Parameters:
    ///   - query: (termID, queryWeight) pairs. queryWeight must already be quantized
    ///     (Int32 at QUANT_SCALE). A natural BM25 query has queryWeight = QUANT_SCALE
    ///     (i.e. 100) per term.
    ///   - k: number of results to return.
    ///   - algorithm: `.wand` or `.blockMaxWand`. Both return identical results.
    /// - Returns: Up to k SparseHit values, score descending, item_id ascending on ties.
    public func topK(
        query: [(termID: UInt32, queryWeight: Int32)],
        k: Int,
        algorithm: Algorithm = .blockMaxWand
    ) -> [SparseHit] {
        guard k > 0, !query.isEmpty else { return [] }

        // Build cursors for all query terms that have posting lists.
        var cursors = buildCursors(for: query)
        guard !cursors.isEmpty else { return [] }
        return rankedHits(&cursors, k: k, algorithm: algorithm)
    }

    #if DEBUG
    /// `topK` with the cursors' work counted: the same hits, plus the block
    /// lookups, block boundary comparisons and cursor moves the query made.
    /// Test seam, not product API (DEBUG only).
    func _testTopKCounting(
        query: [(termID: UInt32, queryWeight: Int32)],
        k: Int,
        algorithm: Algorithm = .blockMaxWand
    ) -> (hits: [SparseHit], blockLookups: Int, boundaryComparisons: Int, postingSteps: Int) {
        guard k > 0, !query.isEmpty else { return ([], 0, 0, 0) }
        let counters = CursorCounters()
        var cursors = buildCursors(for: query)
        for i in cursors.indices { cursors[i].counters = counters }
        let hits = cursors.isEmpty ? [] : rankedHits(&cursors, k: k, algorithm: algorithm)
        return (hits, counters.blockLookups, counters.boundaryComparisons, counters.postingSteps)
    }
    #endif

    /// Run `algorithm` over built cursors and convert to the SparseHit surface.
    private func rankedHits(_ cursors: inout [PostingCursor], k: Int, algorithm: Algorithm) -> [SparseHit] {
        let results: [(ordinal: ItemOrdinal, score: Int64)]
        switch algorithm {
        case .wand:
            results = runWAND(&cursors, k: k)
        case .blockMaxWand:
            results = runBMW(&cursors, k: k)
        }

        // Convert integer scores to float for the SparseHit surface.
        // The integer score = Σ query_weight * impact; dividing by
        // QUANT_SCALE² recovers approximate BM25 scale, but we expose
        // the raw integer score divided by QUANT_SCALE for consumer
        // convenience. This matches the SparseHit contract in SparseHit.swift.
        // Ordinals map back to item ids here, at the boundary.
        return results.map { hit in
            SparseHit(itemID: itemIDs[Int(hit.ordinal)], impact: Float(hit.score) / Float(invertedIndexQuantScale))
        }
    }
}
