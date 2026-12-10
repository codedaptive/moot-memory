import FactExtractionKit
import Foundation

#if os(macOS)
/// Product activation entrypoint for CoreAI Tiny. Both interfaces share one
/// actor-owned native engine; the shaped adapter never loads a parallel copy.
public enum CoreAITinyFactExtractorFactory {
    /// Validate the existing package without loading either model. Product
    /// activation sends the extraction graph through its shared runtime.
    public static func packageLocations(_ packageURL: URL) throws -> (asset: URL, tokenizer: URL, revision: String) {
        let package = try JSONDecoder().decode(NativeFactPackage.self, from: Data(contentsOf: packageURL))
        try package.validate()
        guard package.mode == "all" else {
            throw FactExtractionError.invalidRequest("shared shaped extraction requires extract-all; qualification has its own duty")
        }
        return (URL(fileURLWithPath: package.extractorAsset),
                URL(fileURLWithPath: package.extractorTokenizer), package.extractorRevision)
    }

    public static func make(packageURL: URL,
                            log: @escaping @Sendable (String) -> Void = { _ in }) throws -> TinyFactExtractorWrapper {
        let native = try CoreAIShapedFactExtractor(packageURL: packageURL, log: log)
        let shaped = TinyFactTemplateAdapter(spec: native.spec) { prompt, budget in
            try await native.generateShapedPrompt(prompt, budget: budget)
        }
        return TinyFactExtractorWrapper(legacy: native, shaped: shaped)
    }
}
#endif
