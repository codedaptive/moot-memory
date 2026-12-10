#if os(macOS) && canImport(CoreAI)
import FactExtractionKit
import Foundation
import ModelRuntimeKit

/// The NuExtract engine `mootai serve` runs inside the mootai child through
/// `TinyExtractionOperation`. The model and its KV cache live in that child. Requests are
/// serialised by the actor because the engine owns a single KV cache.
///
/// The engine loads on the first request and is kept for the actor's lifetime:
/// this actor has no unload operation. Core AI does not return an unloaded
/// engine's memory to the process (six load-run-unload cycles in one process
/// grew from 129 MiB to 4,457 MiB), so an unload-and-reload path would leak each
/// cycle. Memory reclamation belongs to the child process lifecycle, not this
/// actor.
public actor CoreAINuExtractInlineFactExtractor: FactExtractor, NativeFactPromptGenerator, RuntimeLoadCounting {
    public nonisolated let spec: FactExtractorModelSpec
    public nonisolated let executionIdentity: String?
    private var run: (@Sendable (FactExtractionRequest) async throws -> FactExtractionResponse)?
    private let configuration: CoreAINuExtractWorkerConfiguration?
    private var nativeRuntime: CoreAINuExtractRuntime?
    private let aroundLoad: AroundLoad?
    private let placements: ModelPlacements

    /// Called just before the engine loads; the closure it returns is called
    /// once the load has returned or thrown. A caller can write and remove a
    /// load sentinel here so a load that aborts the process is known at the
    /// next launch.
    public typealias AroundLoad = @Sendable () -> @Sendable () -> Void

    /// Host the engine in the mootai child from its extraction configuration.
    /// The engine loads on the first request, so the factory stays synchronous
    /// and an estate whose duty never fires never pays the load. `aroundLoad`
    /// brackets that load (nil: nothing). The load's placement is recorded in
    /// `placements`.
    public init(configuration: CoreAINuExtractWorkerConfiguration, aroundLoad: AroundLoad? = nil,
                placements: ModelPlacements = .shared) {
        self.spec = Self.inlineSpec(configuration.spec)
        self.executionIdentity = configuration.executionIdentity
        self.configuration = configuration
        self.run = nil
        self.aroundLoad = aroundLoad
        self.placements = placements
    }

    /// The host seam: `spec` and the call that answers a request. Tests
    /// hand in a closure; `init(configuration:)` loads the engine.
    public init(spec: FactExtractorModelSpec,
                run: @escaping @Sendable (FactExtractionRequest) async throws -> FactExtractionResponse) {
        self.spec = spec
        self.executionIdentity = nil
        self.configuration = nil
        self.run = run
        self.aroundLoad = nil
        self.placements = .shared
    }

    /// The worker's spec with the host named in the provider id, so a fact
    /// row records which host extracted it.
    public static func inlineSpec(_ spec: FactExtractorModelSpec) -> FactExtractorModelSpec {
        FactExtractorModelSpec(
            providerID: "apple-coreai-nuextract-inline",
            modelID: spec.modelID,
            modelVersion: spec.modelVersion,
            schemaVersion: spec.schemaVersion,
            extractorKind: spec.extractorKind,
            maximumInputCharacters: spec.maximumInputCharacters,
            maximumFactsPerSource: spec.maximumFactsPerSource)
    }

    /// 1 once the engine has compiled the asset, 0 before: the runtime
    /// re-verifies the package after the compile.
    public func loadGeneration() -> UInt64 { nativeRuntime == nil ? 0 : 1 }

    private func runtime() async throws -> CoreAINuExtractRuntime {
        if let nativeRuntime { return nativeRuntime }
        guard let configuration else { throw FactExtractionError.unavailable("NuExtract engine has no native configuration") }
        let finished = aroundLoad?()
        defer { finished?() }
        let loaded = try await CoreAINuExtractRuntime(configuration: configuration, placements: placements)
        nativeRuntime = loaded
        return loaded
    }

    public func generatePrompt(_ prompt: String, budget: FactWorkBudget) async throws -> String {
        try await runtime().generatePrompt(prompt, budget: budget)
    }

    public func extract(_ request: FactExtractionRequest) async throws -> FactExtractionResponse {
        if run == nil, configuration != nil {
            let runtime = try await self.runtime()
            run = { request in try await runtime.extract(request) }
        }
        guard let run else {
            throw FactExtractionError.unavailable("NuExtract engine is unavailable")
        }
        return try await run(request)
    }
}

private actor CoreAINuExtractRuntime {
    let spec: FactExtractorModelSpec
    private let generate: @Sendable (String, FactWorkBudget) async throws -> String

    init(configuration: CoreAINuExtractWorkerConfiguration, placements: ModelPlacements) async throws {
        spec = configuration.spec
        let engine = try await CoreAINuExtractEngine(assetURL: configuration.assetURL,
            tokenizerURL: configuration.tokenizerURL, maximumNewTokens: configuration.maximumNewTokens,
            prefillTokens: configuration.prefillTokens, preferredUnit: configuration.preferredUnit,
            placements: placements)
        generate = { prompt, budget in try await engine.generate(prompt, budget: budget) }
    }

    func generatePrompt(_ prompt: String, budget: FactWorkBudget) async throws -> String {
        try await generate(prompt, budget)
    }

    func extract(_ request: FactExtractionRequest) async throws -> FactExtractionResponse {
        guard request.maximumFacts > 0, request.maximumFacts <= spec.maximumFactsPerSource,
              request.sourceText.unicodeScalars.count <= spec.maximumInputCharacters else {
            throw FactExtractionError.invalidRequest("request exceeds the configured NuExtract recipe")
        }
        let raw = try await generate(NuExtractFactCodec.prompt(for: request),
            FactWorkBudget(maximumInputTokens: 8192, maximumChunks: 1, maximumFacts: request.maximumFacts))
        return try NuExtractFactCodec.response(from: raw, request: request, spec: spec)
    }
}
#endif
