#if os(macOS) && canImport(CoreAI)
import FactExtractionKit
import Foundation
import ModelRuntimeKit

/// The Tiny extractor's bench workload in the mootai child (ModelRuntimeKit
/// `ModelBench`).
public enum TinyExtractionBench {
    /// The input bound of every bench prompt, in tokens (both ports).
    public static let benchPromptTokens = 2_048

    /// `prompts` generated one per call through the engine `extractor`
    /// configures, held by the host (`TinyHostedEngine`). The first call loads
    /// the engine; its placement, its engine refusal or its failure is
    /// recorded as the host's load state.
    public static func benchExtraction(host: ModelHost, extractor: CoreAINuExtractWorkerConfiguration, prompts: [String],
                                       repeats: Int, now: @Sendable () -> ContinuousClock.Instant,
                                       minimumSeconds: Double = 0,
                                       afterLoad: () async -> Void = {}) async -> ModelBenchReport {
        let budget = FactWorkBudget(maximumInputTokens: benchPromptTokens, maximumChunks: 1,
                                    maximumFacts: extractor.maximumFactsPerSource, deadlineUnixMilliseconds: nil)
        let model = TinyExtractionOperation.model
        return await ModelBench.run(model: model, kind: "nuextract", inputs: prompts.count, repeats: repeats,
                                    host: host, now: now, minimumSeconds: minimumSeconds, afterLoad: afterLoad, first: {
            do {
                let engine = try await TinyHostedEngine.hosted(on: host, configuration: extractor)
                _ = try await engine.recording(on: host) { try await $0.generatePrompt(prompts[0], budget: budget) }
            } catch {
                // An engine refusal is already recorded, as waiting.
                if !(error is ModelEngineRefusal) { await host.record(model, failure: error) }
                throw error
            }
        }, item: { index in
            let engine = try await TinyHostedEngine.hosted(on: host, configuration: extractor)
            _ = try await engine.extractor.generatePrompt(prompts[index], budget: budget)
        })
    }
}
#endif
