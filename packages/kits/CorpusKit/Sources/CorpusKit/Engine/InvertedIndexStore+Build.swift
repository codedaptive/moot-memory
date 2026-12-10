// InvertedIndexStore+Build.swift
//
// Building the BM25-weighted `InvertedIndex` and the convenience top-k reads.

import Foundation

extension InvertedIndexStore {

    // MARK: - Index building

    /// Build (or return cached) InvertedIndex with BM25-weighted impacts from the
    /// durable iix_* tables.
    ///
    /// Uses the RAM mirror when present; otherwise loads term frequencies and
    /// document lengths from storage into transient locals. The built index is
    /// cached, but a transient load does not repopulate the RAM mirror.
    ///
    /// - Parameter parameters: BM25 k1/b.
    /// - Returns: (InvertedIndex, term mapping) ready for querying.
    public func buildIndex(
        parameters: BM25Parameters = BM25Parameters()
    ) async throws -> (index: InvertedIndex, termMapping: [String: UInt32]) {
        if let cached = cachedPair, !isDirty { return cached }
        // Snapshot the mutation generation before any suspension point. This
        // actor is reentrant at `await`, so a mutation (remove/deleteAll/index/
        // foldPostings) can run while the SQLite loads below are suspended and
        // bump the generation. If it does, the snapshot we build is stale and we
        // must NOT publish it or clear `isDirty` — otherwise an interleaved
        // remove would be masked and stale postings cached until the next write.
        let builtFromGeneration = dirtyGeneration
        // use RAM maps when ramResident, else load from SQLite.
        let termFreqs: BM25Weighting.TermFreqTable
        let docLengths: [String: Int]
        if let rt = ramTermFreqs, let rd = ramDocLengths {
            termFreqs = rt; docLengths = rd
        } else {
            termFreqs = try await loadTermFreqsTransient()
            docLengths = try await loadDocLengthsTransient()
        }
        let pair = BM25Weighting.build(
            termFreqs: termFreqs,
            docLengths: docLengths,
            parameters: parameters
        )
        // Only cache + mark clean if no mutation interleaved during the awaits.
        // If one did, return this (possibly-stale) pair to the current caller but
        // leave `isDirty` set so the NEXT buildIndex rebuilds from fresh state —
        // staleness is bounded to this single call, never persisted.
        if dirtyGeneration == builtFromGeneration {
            cachedPair = pair
            isDirty = false
        }
        return pair
    }

    // MARK: - Convenience top-k

    /// Build the index and return top-k SparseHit results for tokenized query terms.
    ///
    /// - Parameters:
    ///   - queryTerms: tokenized query terms.
    ///   - k: number of results.
    ///   - parameters: BM25 k1/b.
    ///   - algorithm: WAND or BMW (default BMW).
    /// - Returns: SparseHit array, score descending.
    public func topK(
        queryTerms: [String],
        k: Int,
        parameters: BM25Parameters = BM25Parameters(),
        algorithm: InvertedIndex.Algorithm = .blockMaxWand
    ) async throws -> [SparseHit] {
        let (index, termMapping) = try await buildIndex(parameters: parameters)
        let query = BM25Weighting.queryPairs(queryTerms: queryTerms, termMapping: termMapping)
        return index.topK(query: query, k: k, algorithm: algorithm)
    }

    /// Top-k BM25 over the items `isAllowed` admits (scope-first lexical
    /// read, `InvertedIndex.scopedTopK`).
    public func topK(
        queryTerms: [String],
        k: Int,
        parameters: BM25Parameters = BM25Parameters(),
        isAllowed: (String) -> Bool
    ) async throws -> [SparseHit] {
        let (index, termMapping) = try await buildIndex(parameters: parameters)
        let query = BM25Weighting.queryPairs(queryTerms: queryTerms, termMapping: termMapping)
        return index.scopedTopK(query: query, k: k, isAllowed: isAllowed)
    }
}
