#if os(macOS) && canImport(CoreAI)
import FactExtractionKit
import ModelRuntimeKit

/// The Tiny engine a mootai child's host holds (`ModelHost.hostedModel`),
/// with the record its load writes its placement to: its own, so the host
/// learns this engine's placement and no other load's, without comparing
/// records before and after.
struct TinyHostedEngine: Sendable {
    let extractor: CoreAINuExtractInlineFactExtractor
    let placements: ModelPlacements

    /// The engine `host` holds for `configuration`, made on the first request;
    /// it loads on its first use.
    static func hosted(on host: ModelHost, configuration: CoreAINuExtractWorkerConfiguration) async throws -> Self {
        try await host.hostedModel(TinyExtractionOperation.model) {
            let placements = ModelPlacements()
            return TinyHostedEngine(
                extractor: CoreAINuExtractInlineFactExtractor(configuration: configuration, placements: placements),
                placements: placements)
        }
    }

    /// `work` on the engine, with its load recorded as `host`'s load state:
    /// each placement the engine recorded since the last call goes to
    /// `ModelPlacements.shared` (which the wire's `decorate` sends to the
    /// parent) and the latest becomes the host's placement; an engine refusal
    /// (`ModelEngineRefusal`) is recorded as the host's failure, so the model
    /// waits.
    ///
    /// - Throws: `work`'s error.
    func recording<T>(on host: ModelHost, _ work: (CoreAINuExtractInlineFactExtractor) async throws -> T)
        async throws -> T {
        do {
            let value = try await work(extractor)
            await recordPlacements(on: host)
            return value
        } catch let refused as ModelEngineRefusal {
            await host.record(TinyExtractionOperation.model, failure: refused)
            throw refused
        } catch {
            await recordPlacements(on: host)
            throw error
        }
    }

    private func recordPlacements(on host: ModelHost) async {
        let unsent = placements.takeUnsent()
        for placement in unsent { ModelPlacements.shared.record(placement) }
        guard let latest = unsent.last else { return }
        await host.record(TinyExtractionOperation.model, placement: MootAIWire.hosted(latest))
    }
}
#endif
