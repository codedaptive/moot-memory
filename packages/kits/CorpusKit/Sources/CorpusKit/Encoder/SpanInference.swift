// SpanInference.swift
//
// The pooled-vector inference seam a `ProviderSpanEncoder` drives.

import Foundation

/// The pooled-vector inference seam a `ProviderSpanEncoder` drives.
///
/// Implementations return one pooled (NOT yet normalised) vector per input
/// text, in input order. An empty text may return `[]`; the encoder maps it
/// to the zero vector. Everything else must be `spec.dim` floats.
public protocol SpanInference: Sendable {
    /// Pooled vectors for `texts`, one per text, same order.
    func pooledBatch(_ texts: [String]) async throws -> [[Float]]
    /// Where the model was loaded to run, or `nil` when the runtime has no
    /// compute-unit choice (see `ComputePlacement`).
    func computePlacement() async -> ComputePlacement?
    /// Load the model with the Neural Engine preferred again when it asked
    /// for the engine and is on a fallback; a no-op on the engine and for a
    /// model an operator put on the GPU or the CPU. The bulk lanes (the
    /// span-encode duty, the fact-vector pass) call it before they encode.
    func reattemptEngine() async
}
