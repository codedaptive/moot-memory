#if os(macOS) && canImport(CoreAI)
import CorpusKitProviders
import Foundation
import ModelRuntimeKitProviders

/// CorpusKit's `CoreAIEngineGuard` as the guard ModelRuntimeKit's
/// `CoreAIModelLoad` runs every Neural Engine rung under: the product sets it
/// once (`CoreAIModelLoad.engineGuard`) before its first fact-chain load
/// (FACTEXTRACTIONKIT_SPEC § The compute ladder).
///
/// Core AI answers an engine without resources (`Code=54 "no ANE
/// resources"`) either by throwing or by compiling the whole graph for the
/// GPU without an error and caching that program under the asset's entry.
/// The guard reads the second case from this process's log, removes the entry
/// and throws `CoreAIEngineRefusal`, so a refused compile is never used under
/// the engine's label; a log that cannot be read is a refusal too. An engine
/// load that throws the purge signature
/// (`CoreAIEngineGuard.isPurgedSpecialization`) has its entry cleared and is
/// loaded once more; the log read after it decides.
public struct CorpusEngineCompileGuard: CoreAIEngineCompileGuard {
    public init() {}

    public func compile<T>(_ asset: URL, _ load: () async throws -> T) async throws -> T {
        try await CoreAIEngineGuard.compile(asset, load)
    }
}
#endif
