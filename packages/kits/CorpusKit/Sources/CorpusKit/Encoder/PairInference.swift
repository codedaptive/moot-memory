// PairInference.swift
//
// The pair-logit inference seam a `ProviderPairScorer` drives. Logit values
// from a real model may differ by port (Core AI vs candle); the shape of this
// contract is what the two ports keep identical.

import Foundation

/// The pair-logit inference seam a `ProviderPairScorer` drives.
///
/// Implementations tokenize each pair, run the classifier and return the
/// raw logit per span in input order. The seam is text-in so that the
/// tokenizer stays with the runtime that owns the vocabulary, exactly as
/// `SpanInference` does for the sentence encoder.
public protocol PairInference: Sendable {
    /// The runtime's name (`coreai`, `candle`, or a test double's own name).
    var backend: String { get }
    /// The compiled fixed sequence length for this inference runtime, when
    /// one is known. The Core AI asset's longest entrypoint is 512, the
    /// profile's `maxSequence`, so it adds no tighter clamp and reports `nil`.
    /// The candle runtime reports `max_position_embeddings` from `config.json`.
    /// Both values are exposed here so
    /// `PairScorerFactory` can clamp the tokenizer to the tighter limit
    /// without loading the model a second time. Returns `nil` when no fixed
    /// length is known (e.g. test doubles).
    var fixedLength: Int? { get }
    /// Raw logits for `spans` against `query`, one per span, same order.
    func logits(query: String, spans: [String]) async throws -> [Float]
    /// Where the model was loaded to run, or `nil` when the runtime has no
    /// compute-unit choice (see `ComputePlacement`).
    func computePlacement() async -> ComputePlacement?
    /// Load the model with the Neural Engine preferred again when it asked
    /// for the engine and is on a fallback; a no-op on the engine and for a
    /// model an operator put on the GPU or the CPU. The rerank lane calls it
    /// before it scores.
    func reattemptEngine() async
}
