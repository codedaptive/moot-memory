// CoreAIEntrypointActor+Run.swift
//
// One prediction of the Core AI encoder model: the shape's entrypoint, looked
// up on first use, its inputs built by `makeInput`
// (CoreAIEntrypointActor+Input.swift), and its output read back as `Float`s.

import Foundation
import CorpusKit

import CoreAI

extension CoreAIEntrypointActor where Model == AIModel, Function == InferenceFunction {
    /// Run the entrypoint for `shape` (the ladder's function name for it,
    /// prefix included) on `inputs` and return its `outputName` array
    /// converted to `Float`, row-major, with its shape.
    ///
    /// - Throws: `EncoderError.modelDead` at once when the model is dead;
    ///   `EncoderError.deadlineExceeded` when the entrypoint lookup or the
    ///   prediction did not return within its bound (the model is then dead);
    ///   `EncoderError.inferenceFailed` for a missing entrypoint, an input or
    ///   output of the wrong type or shape, or a runtime error (a runtime
    ///   error, a `CancellationError` Core AI's prediction threw included,
    ///   also marks the model dead); `CancellationError` when the caller was
    ///   cancelled.
    func run(shape: InferenceShape, inputs: [String: InputValues]) async throws -> (values: [Float], shape: [Int]) {
        if let dead = gate.deadReason { throw EncoderError.modelDead(dead) }
        let function = try await function(named: ladder.entrypointName(for: shape))
        var arrays: [String: NDArray] = [:]
        for name in inputNames {
            guard let values = inputs[name] else {
                throw EncoderError.inferenceFailed("\(modelID): no values for input '\(name)'")
            }
            arrays[name] = try Self.makeInput(function, named: name, shape: shape, values: values, modelID: modelID)
        }
        let output: NDArray?
        do {
            output = try await gate.run("prediction") { [arrays, outputName] in
                var outputs = try await function.run(inputs: arrays)
                return outputs.remove(outputName)?.ndArray
            }
        } catch where EngineLoadPolicy.passesThrough(error) {
            // Only the caller's own cancellation passes through; a CancellationError Core AI's prediction threw is
            // a runtime error like any other, and the gate has marked the model dead. One race is harmless: a
            // caller cancelled just after Core AI's own CancellationError gets CancellationError, with the model
            // already dead.
            throw error
        } catch {
            throw EncoderError.inferenceFailed("\(modelID): prediction: \(error)")
        }
        guard let output else {
            throw EncoderError.inferenceFailed("\(modelID): prediction returned no '\(outputName)' output")
        }
        return try Self.floats(from: output, named: outputName, modelID: modelID)
    }

    /// The entrypoint `name`, looked up on first use, off the actor and
    /// bounded (`CoreAICallGate.lookup`), and kept. The actor may be
    /// re-entered while the lookup runs: when a re-attempt replaced the model
    /// meanwhile, the function belongs to the old model and is looked up again
    /// on the current one (or taken from `functions` if another call has).
    ///
    /// A lookup overrun (`EncoderError.deadlineExceeded`, the model then
    /// dead), a dead model, and the caller's own cancellation pass through
    /// unchanged (`EngineLoadPolicy.passesThrough`); every other lookup error,
    /// a `CancellationError` that is not the caller's included, is
    /// `EncoderError.inferenceFailed` and marks nothing. Today only the
    /// caller's cancellation can reach the catch as a `CancellationError`,
    /// because `validatedFunction` wraps every Core AI error as `loadFailed`;
    /// the catch states the rule through the shared check so it holds if that
    /// wrapping changes.
    private func function(named name: String) async throws -> InferenceFunction {
        while true {
            if let function = functions[name] { return function }
            let lookedUpFor = generation
            let function: InferenceFunction
            do {
                function = try await gate.lookup("entrypoint '\(name)' lookup") { [model, inputNames, outputName] in
                    try Self.validatedFunction(model, named: name, inputNames: inputNames, outputName: outputName)
                }
            } catch where EngineLoadPolicy.passesThrough(error) {
                throw error
            } catch {
                throw EncoderError.inferenceFailed("\(modelID): \(error)")
            }
            guard lookedUpFor == generation else { continue }
            functions[name] = function
            return function
        }
    }
}
