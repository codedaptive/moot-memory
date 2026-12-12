// CoreAIEntrypointActor+CoreAI.swift
//
// The production load of the Core AI model: it builds the call gate and the
// asset loader and hands both to the actor's generic init.

import Foundation
import CorpusKit

import CoreAI

extension CoreAIEntrypointActor where Model == AIModel, Function == InferenceFunction {
    /// Load `assetURL` on `computeUnit` under `policy`, each unit attempt
    /// bounded by `bounds.load`; its ladder is read from the function names
    /// that start with `functionPrefix` (empty for a one-asset export).
    ///
    /// - Throws: `EncoderError.loadFailed` when Core AI rejects the asset on
    ///   every unit it tried, or the asset carries no shape entrypoint, or
    ///   its smallest lacks an input in `inputNames` or the output
    ///   `outputName`; `EncoderError.deadlineExceeded` when an attempt did not
    ///   return within `bounds.load`.
    init(assetURL: URL, modelID: String, functionPrefix: String, inputNames: [String], outputName: String,
         computeUnit: ComputePlacement.Unit, policy: EngineLoadPolicy = .live,
         bounds: CoreAICallBounds = .live) async throws {
        // No actor exists before `self.init`, so the load runs nonisolated.
        let (loaded, placement) = try await policy.load(isolation: nil, requesting: computeUnit) { attempt in
            try await CoreAICallGate.load(asset: assetURL.lastPathComponent, bound: bounds.load, sleep: bounds.sleep) {
                try await Self.open(
                    assetURL, unit: attempt, functionPrefix: functionPrefix, inputNames: inputNames, outputName: outputName)
            }
        }
        self.init(
            modelID: modelID, inputNames: inputNames, outputName: outputName, requestedUnit: computeUnit,
            policy: policy, gate: CoreAICallGate(modelID: modelID, bounds: bounds), loaded: loaded,
            placement: placement,
            open: { [assetURL, functionPrefix, inputNames, outputName] unit in
                try await Self.open(
                    assetURL, unit: unit, functionPrefix: functionPrefix, inputNames: inputNames, outputName: outputName)
            })
    }
}
