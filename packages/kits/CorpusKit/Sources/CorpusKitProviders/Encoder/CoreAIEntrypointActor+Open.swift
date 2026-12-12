// CoreAIEntrypointActor+Open.swift
//
// One load attempt of the Core AI encoder model and the entrypoint check it
// and the lookup share.

import Foundation
import CorpusKit

import CoreAI

extension CoreAIEntrypointActor where Model == AIModel, Function == InferenceFunction {

    /// One load attempt: the model on `unit` (its Core AI options), the
    /// shape ladder read from its function names that start with
    /// `functionPrefix`, and the smallest shape's entrypoint validated.
    static func open(_ assetURL: URL, unit: ComputePlacement.Unit, functionPrefix: String, inputNames: [String],
                     outputName: String) async throws -> (model: AIModel, ladder: ShapeLadder, probe: InferenceFunction) {
        let model: AIModel
        do {
            // The engine attempt under the Neural Engine rule's guard: a compile
            // that met an engine refusal (Core AI then compiles for the GPU
            // without an error) is discarded and refused, and the policy treats
            // it as the transient refusal it is (retried, then an explicit,
            // reported fallback). The GPU and CPU attempts are that fallback and
            // ask for no engine, so they are not guarded: a log that cannot be
            // read must not take the fallback away too.
            if unit == .neuralEngine {
                model = try await CoreAIEngineGuard.compile(assetURL) {
                    try await AIModel(contentsOf: assetURL, options: unit.specializationOptions)
                }
            } else {
                model = try await AIModel(contentsOf: assetURL, options: unit.specializationOptions)
            }
        } catch let refusal as CoreAIEngineRefusal {
            throw EncoderError.engineRefused(refusal.description)
        } catch {
            throw EncoderError.loadFailed("\(assetURL.lastPathComponent): \(error)")
        }
        let ladder: ShapeLadder
        do {
            ladder = try ShapeLadder(entrypointNames: model.functionNames, prefix: functionPrefix)
        } catch {
            throw EncoderError.loadFailed("\(assetURL.lastPathComponent): \(error)")
        }
        let probe = try validatedFunction(
            model, named: ladder.entrypointName(for: ladder.smallest), inputNames: inputNames, outputName: outputName)
        return (model, ladder, probe)
    }

    /// The function `name` of `model`, checked for every input in
    /// `inputNames` and the output `outputName`.
    static func validatedFunction(_ model: AIModel, named name: String, inputNames: [String], outputName: String)
        throws -> InferenceFunction {
        let loaded: InferenceFunction?
        do {
            loaded = try model.loadFunction(named: name)
        } catch {
            throw EncoderError.loadFailed("entrypoint '\(name)': \(error)")
        }
        guard let function = loaded else {
            throw EncoderError.loadFailed("no entrypoint '\(name)'")
        }
        let inputs = Set(function.descriptor.inputNames)
        for input in inputNames where !inputs.contains(input) {
            throw EncoderError.loadFailed("entrypoint '\(name)': inputs \(inputs.sorted()) lack '\(input)'")
        }
        guard function.descriptor.outputNames.contains(outputName) else {
            throw EncoderError.loadFailed(
                "entrypoint '\(name)': outputs \(function.descriptor.outputNames) lack '\(outputName)'")
        }
        return function
    }
}
