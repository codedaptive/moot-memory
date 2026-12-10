import FactExtractionKit
import Foundation

#if os(macOS) && canImport(CoreAI)
import CoreAI

extension CoreAINuExtractEngine {
    /// `prefill_b` over `tokens` padded to exactly `prefillTokens`, into fresh
    /// caches. Padding positions are masked out, and the logits are read at the
    /// last real token, so the shape changes no token's attention.
    func prefill(_ tokens: [Int32]) async throws -> Int32 {
        guard !tokens.isEmpty, tokens.count <= prefillTokens else {
            throw FactExtractionError.needsSubdivision("prompt exceeds the fixed prefill shape")
        }
        let shape = prefillTokens
        var inputIDs = [Int32](repeating: 0, count: shape)
        var prefillMask = [Int32](repeating: 0, count: shape)
        for index in tokens.indices {
            inputIDs[index] = tokens[index]
            prefillMask[index] = 1
        }
        // The old cache goes first, so a prefill never holds two full caches. A state
        // view may not depend on a stored property, so the fresh arrays are locals
        // until the run returns.
        keyCache = NDArray(shape: [1], scalarType: cacheScalarType)
        valueCache = NDArray(shape: [1], scalarType: cacheScalarType)
        var key = NDArray(shape: [layers, 1, heads, cacheLength, headDimension], scalarType: cacheScalarType)
        var value = NDArray(shape: [layers, 1, heads, cacheLength, headDimension], scalarType: cacheScalarType)
        var states = InferenceFunction.MutableViews()
        states.insert(&key, for: "cache_k")
        states.insert(&value, for: "cache_v")
        var output = try await prefillFunction.run(inputs: [
            "input_ids": NDArray(scalars: inputIDs, shape: [1, shape]),
            "attention_mask": NDArray(scalars: prefillMask, shape: [1, shape]),
            "position": NDArray(scalars: [Int32(tokens.count - 1)], shape: [1]),
        ], states: states)
        guard let logits = output.remove("logits")?.ndArray else {
            throw FactExtractionError.inferenceFailed(
                "NuExtract prefill returned no logits")
        }
        keyCache = key
        valueCache = value
        return try argmax(logits)
    }

    /// `decode_b` for one token at `position`, under `tinyStepMask`.
    func step(_ token: Int32, at position: Int) async throws -> Int32 {
        // A state view may not depend on a stored property: the cache moves into
        // locals for the run (a swap, so the arrays stay uniquely held and are
        // never copied) and back afterwards, also when the run throws.
        var key = NDArray(shape: [1], scalarType: cacheScalarType)
        var value = NDArray(shape: [1], scalarType: cacheScalarType)
        swap(&key, &keyCache)
        swap(&value, &valueCache)
        defer {
            swap(&key, &keyCache)
            swap(&value, &valueCache)
        }
        var states = InferenceFunction.MutableViews()
        states.insert(&key, for: "cache_k")
        states.insert(&value, for: "cache_v")
        var output = try await decodeFunction.run(inputs: [
            "input_ids": NDArray(scalars: [token], shape: [1, 1]),
            "attention_mask": NDArray(scalars: tinyStepMask(position: position, capacity: cacheLength), shape: [1, cacheLength]),
            "cache_pos": NDArray(scalars: [Int32(position)], shape: [1]),
        ], states: states)
        guard let stepLogits = output.remove("logits")?.ndArray else {
            throw FactExtractionError.inferenceFailed(
                "NuExtract decode returned no logits")
        }
        return try argmax(stepLogits)
    }

    /// `extend_b` for a chunk at `start`, with inputs from `tinyExtendInputs`.
    /// It writes all E cache positions from `start`, so a chunk that would end
    /// past the cache is refused here as well as never sent by the decoder.
    func extend(_ tokens: [Int32], at start: Int) async throws -> Int32 {
        guard let extendFunction, let extendTokens, !tokens.isEmpty, tokens.count <= extendTokens,
              start > 0, start + extendTokens <= cacheLength else {
            throw FactExtractionError.inferenceFailed("NuExtract extend chunk does not fit the model cache")
        }
        let inputs = tinyExtendInputs(tokens: tokens, start: start, length: extendTokens, capacity: cacheLength)
        // The same cache swap as `step`.
        var key = NDArray(shape: [1], scalarType: cacheScalarType)
        var value = NDArray(shape: [1], scalarType: cacheScalarType)
        swap(&key, &keyCache)
        swap(&value, &valueCache)
        defer {
            swap(&key, &keyCache)
            swap(&value, &valueCache)
        }
        var states = InferenceFunction.MutableViews()
        states.insert(&key, for: "cache_k")
        states.insert(&value, for: "cache_v")
        var output = try await extendFunction.run(inputs: [
            "input_ids": NDArray(scalars: inputs.inputIDs, shape: [1, extendTokens]),
            "attention_mask": NDArray(scalars: inputs.mask, shape: [1, cacheLength]),
            "start": NDArray(scalars: [inputs.start], shape: [1]),
            "position": NDArray(scalars: [inputs.position], shape: [1]),
        ], states: states)
        guard let chunkLogits = output.remove("logits")?.ndArray else {
            throw FactExtractionError.inferenceFailed("NuExtract extend returned no logits")
        }
        return try argmax(chunkLogits)
    }

    private func argmax(_ logits: NDArray) throws -> Int32 {
        switch logits.scalarType {
        case .float16:
            guard let values = logits.view(as: Float16.self).contiguousElements,
                  !values.isEmpty else {
                throw FactExtractionError.inferenceFailed("NuExtract logits are not contiguous")
            }
            var best = 0
            for index in 1..<values.count where values[index] > values[best] { best = index }
            return Int32(best)
        case .float32:
            guard let values = logits.view(as: Float.self).contiguousElements,
                  !values.isEmpty else {
                throw FactExtractionError.inferenceFailed("NuExtract logits are not contiguous")
            }
            var best = 0
            for index in 1..<values.count where values[index] > values[best] { best = index }
            return Int32(best)
        default:
            throw FactExtractionError.inferenceFailed(
                "NuExtract logits use an unsupported scalar type")
        }
    }
}
#endif
