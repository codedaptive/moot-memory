// EngineLoadPolicy+Load.swift
//
// The load ladder of `EngineLoadPolicy`: a transient engine refusal retried,
// then each later unit of the fallback order.

import Foundation
import ModelRuntimeKit
import CorpusKit

extension EngineLoadPolicy {

    /// `attempt`, retried while it throws a transient error, `tries` times in
    /// all. `attempt` runs on the caller's isolation, so an actor's attempt never
    /// leaves the actor; the backoff `sleep` may run on the pool.
    func retryingTransient<T>(
        isolation: isolated (any Actor)? = #isolation, _ attempt: nonisolated(nonsending) () async throws -> T
    ) async throws -> T {
        var failures = 0
        while true {
            do {
                return try await attempt()
            } catch where Self.isTransient(error) && failures + 1 < tries {
                try await sleep(backoff.isEmpty ? .zero : backoff[min(failures, backoff.count - 1)])
                failures += 1
            }
        }
    }

    /// The fallback reason of a model that asked for the engine and was
    /// started on the GPU by `gpuOnly`.
    static let gpuOnlyReason = "MOOTX01_ENCODER_UNIT=gpu"

    /// Load through `attempt` on `requested`, then on each later unit of
    /// `requested.fallbackOrder`; an engine attempt retries a transient
    /// refusal. Returns the value and where it was loaded: on `requested`, or
    /// a fallback carrying the requested unit's refusal. Under `gpuOnly` an
    /// engine request starts at the GPU with no engine attempt, and the
    /// override (`gpuOnlyReason`) is the fallback reason. Under the `.wait`
    /// rule an engine refusal (`isRefusal`) ends the load and is noted
    /// process-wide: no later unit is tried. Another engine failure walks on,
    /// but a GPU rung after a refusal in this process is refused. An attempt
    /// that overran its bound (`EncoderError.deadlineExceeded`) ends the load
    /// under either rule, with no retry and no later unit: the stuck load
    /// still holds the device, and a GPU load after a stuck engine is the
    /// sequence that aborts inside MPSGraph.
    ///
    /// - Throws: cancellation; `EncoderError.deadlineExceeded` when an attempt
    ///   overran; `EncoderError.engineRefused` when the engine refused, or a
    ///   GPU rung was barred, under `.wait`; or the last unit's error when
    ///   every unit refuses.
    func load<T>(
        isolation: isolated (any Actor)? = #isolation, requesting requested: ComputePlacement.Unit,
        _ attempt: (ComputePlacement.Unit) async throws -> T
    ) async throws -> (T, ComputePlacement) {
        let overridden = gpuOnly && requested == .neuralEngine
        var refusal: String? = overridden ? Self.gpuOnlyReason : nil
        var last: (any Error)?
        for unit in (overridden ? ComputePlacement.Unit.gpu : requested).fallbackOrder {
            if unit == .gpu, refusalRule == .wait, refusedInProcess() {
                throw EncoderError.engineRefused(ModelProcessPolicy.gpuLoadBarredReason)
            }
            do {
                let value = unit == .neuralEngine
                    ? try await retryingTransient { try await attempt(unit) }
                    : try await attempt(unit)
                return (value, refusal.map { .fallback(unit, reason: $0) } ?? .on(unit))
            } catch is CancellationError {
                throw CancellationError()
            } catch EncoderError.deadlineExceeded(let overrun) {
                throw EncoderError.deadlineExceeded(overrun)
            } catch {
                if unit == .neuralEngine, refusalRule == .wait, Self.isRefusal(error) {
                    noteRefusal()
                    if let refused = error as? EncoderError { throw refused }
                    throw EncoderError.engineRefused(Self.reason(error))
                }
                if refusal == nil { refusal = Self.reason(error) }
                last = error
            }
        }
        throw last ?? CancellationError()
    }
}
