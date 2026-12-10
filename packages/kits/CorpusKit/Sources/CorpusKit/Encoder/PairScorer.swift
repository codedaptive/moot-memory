// PairScorer.swift
//
// The cross-encoder contract the retrieval-time rerank stage codes against.
// The one concrete scorer shape both ports ship is `ProviderPairScorer`.
//
// Logit values from a real model are allowed to differ by port (Core AI vs
// candle); the SHAPE of this contract is what the two ports keep identical.
// The scorer never sorts, never fuses and never truncates the span list:
// selection and fusion belong to the stage in GeniusLocusKit.


import Foundation

/// A cross encoder over (query, span) pairs.
///
/// `score` returns one finite relevance logit per span, in span order, so
/// `result.count == spans.count` always holds. An empty span list returns
/// an empty array without touching the model. Higher is more relevant; the
/// scale is the model's own and is only ever compared within one call.
public protocol PairScorer: Sendable {
    /// The packaged profile this scorer serves.
    var profile: CrossEncoderProfile { get }
    /// The inference runtime behind the scorer (`coreai`, `candle`, or a
    /// test double's own name); reported on every recall the stage runs.
    var backend: String { get }
    /// Score every `(query, span)` pair.
    func score(query: String, spans: [String]) async throws -> [Float]
    /// Where the model was loaded to run, or `nil` when the runtime has no
    /// compute-unit choice (see `ComputePlacement`).
    func computePlacement() async -> ComputePlacement?
    /// Load the model with the Neural Engine preferred again when it asked
    /// for the engine and is on a fallback; a no-op on the engine and for a
    /// model an operator put on the GPU or the CPU. The rerank lane calls it
    /// before it scores.
    func reattemptEngine() async
}
