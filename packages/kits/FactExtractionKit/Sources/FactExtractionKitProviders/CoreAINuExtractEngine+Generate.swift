import FactExtractionKit
import Foundation

#if os(macOS) && canImport(CoreAI)
extension CoreAINuExtractEngine {
    var capacity: Int { cacheLength }

    var extendLength: Int? { extendTokens }

    /// How many prompt tokens the last `generate` read from the cache.
    var lastReusedTokens: Int { decoder.lastReused }

    func generate(_ prompt: String, budget: FactWorkBudget? = nil) async throws -> String {
        let promptCapacity = cacheLength - maximumNewTokens - 1
        let encoded = tokenizer.encode(prompt)
        guard !encoded.isEmpty, encoded.count <= promptCapacity else {
            throw FactExtractionError.needsSubdivision("prompt exceeds token context including output reserve")
        }
        guard encoded.count <= prefillTokens else {
            throw FactExtractionError.needsSubdivision("prompt exceeds the fixed prefill shape")
        }
        if let budget {
            guard budget.maximumInputTokens > 0, encoded.count <= budget.maximumInputTokens else {
                throw FactExtractionError.needsSubdivision("prompt exceeds shaped input-token budget")
            }
            if let deadline = budget.deadlineUnixMilliseconds,
               UnixMilliseconds.from(Date()) >= deadline {
                throw FactExtractionError.timedOut("shaped generation deadline elapsed before inference")
            }
        }

        // The gate serialises every Core AI run, and with it the decoder's cache bookkeeping.
        await CoreAIExecutionGate.shared.acquire()
        defer { CoreAIExecutionGate.shared.release() }
        return try await decoder.generate(prompt: encoded, steps: self, maximumNewTokens: maximumNewTokens, stopIDs: stopIDs,
            beforeEachToken: {
                try Task.checkCancellation()
                if let budget, let deadline = budget.deadlineUnixMilliseconds,
                   UnixMilliseconds.from(Date()) >= deadline {
                    throw FactExtractionError.timedOut("shaped generation deadline elapsed")
                }
            },
            complete: { NuExtractFactCodec.firstJSONObject(in: tokenizer.decode($0)) })
    }
}
#endif
