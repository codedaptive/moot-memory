// SpanEncoder.swift
//
// The encoder contract the recall rerank stage and the `spanEncode` duty
// code against. The one concrete encoder shape both ports ship is
// `ProviderSpanEncoder`.
//
// Float values from a real model are allowed to differ by port (Core AI vs
// candle); the SHAPE of this contract is what the two ports keep identical.

import Foundation

/// A sentence encoder over span text.
///
/// `encodeQuery` applies `spec.queryPrefix`; `encodeSpans` applies
/// `spec.docPrefix` to each span. Both return L2-normalised vectors of
/// `spec.dim` floats. An empty input string yields the all-zero vector of
/// `spec.dim` (no direction), never a throw.
public protocol SpanEncoder: Sendable {
    /// The registry row this encoder serves.
    var spec: EncoderModelSpec { get }
    /// Encode one query: prefix, pool, L2-normalise.
    func encodeQuery(_ text: String) async throws -> [Float]
    /// Encode spans in order: prefix each, pool, L2-normalise. Output count
    /// and order equal the input's.
    func encodeSpans(_ spans: [String]) async throws -> [[Float]]
    /// Where the model was loaded to run, or `nil` when the runtime has no
    /// compute-unit choice (see `ComputePlacement`).
    func computePlacement() async -> ComputePlacement?
    /// Load the model with the Neural Engine preferred again when it asked
    /// for the engine and is on a fallback; a no-op on the engine and for a
    /// model an operator put on the GPU or the CPU. The bulk lanes (the
    /// span-encode duty, the fact-vector pass) call it before they encode.
    func reattemptEngine() async
}
