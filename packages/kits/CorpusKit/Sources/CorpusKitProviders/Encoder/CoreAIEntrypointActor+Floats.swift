// CoreAIEntrypointActor+Floats.swift
//
// The fp16 output of the Core AI encoder model read back as `Float`s.

import CorpusKit

import CoreAI

extension CoreAIEntrypointActor where Model == AIModel, Function == InferenceFunction {

    /// An fp16 output of rank 1 or 2 as row-major `Float`s and its shape.
    ///
    /// - Throws: `EncoderError.inferenceFailed` when the output is not
    ///   float16 or not rank 1 or 2.
    static func floats(from array: NDArray, named name: String, modelID: String) throws -> (values: [Float], shape: [Int]) {
        guard array.scalarType == .float16 else {
            throw EncoderError.inferenceFailed("\(modelID): '\(name)' is \(array.scalarType), expected float16")
        }
        let shape = array.shape
        guard shape.count == 1 || shape.count == 2 else {
            throw EncoderError.inferenceFailed("\(modelID): '\(name)' has rank \(shape.count), expected 1 or 2")
        }
        let values: [Float] = array.view(as: Float16.self).withUnsafePointer { ptr, viewShape, strides in
            let rows = viewShape[0]
            let columns = viewShape.count == 2 ? viewShape[1] : 1
            let columnStride = viewShape.count == 2 ? strides[1] : 0
            var out = [Float](repeating: 0, count: rows * columns)
            for r in 0..<rows {
                for c in 0..<columns {
                    out[r * columns + c] = Float(ptr[r * strides[0] + c * columnStride])
                }
            }
            return out
        }
        return (values, shape)
    }
}
