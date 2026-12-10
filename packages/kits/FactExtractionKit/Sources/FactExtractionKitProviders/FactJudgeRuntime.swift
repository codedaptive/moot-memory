import CryptoKit
import FactExtractionKit
import Foundation
import ModelRuntimeKit

/// The judge stage through the model runtime: a judge package is loaded,
/// charged and unloaded by `ModelRuntimeManager` as every finder member and
/// the extractor are, so its memory is in the ledger and an idle judge gives
/// way to the next model.
///
/// - The descriptor (`descriptor(package:)`) lists every package file (the
///   manifest and every `files_sha256` entry, with the hashes the package
///   verified), so the manager checks them at load. Its charge is the
///   package's measured-peak receipt (`ModelPackageReceipt`, pinned in
///   `files_sha256`) for a model judge; the stub judge (test-only, no model
///   files) is charged its installed bytes.
/// - A score is one classification (`RuntimeFactJudge`): the candidate and
///   the span travel as JSON in the request text, under the one label
///   `trueLabel`, and the backend (`FactJudgeRuntimeBackend`) answers that
///   label's score with the judge's confidence.
/// - The product factory builds the backend from the package the activation
///   validated (`FactJudgeBackendRegistry`): a fresh judge, whose Core AI
///   assets compile on its first score, in process or in the mootai child
///   (`CoreAIHostedClassifier.backend`). Unloading drops it.
///
/// Rust twin: `fact_extraction_kit_providers::fact_judge_runtime`.
public enum FactJudgeRuntime {
    /// The backend ABI every judge descriptor names; the product factory
    /// dispatches on it.
    public static let backendABI = "fact-judge-v1"
    /// The classification recipe a score request names.
    public static let taskRecipe = "fact-judge-score-v1"
    /// The one label a score request carries; its score is the confidence.
    public static let trueLabel = RuntimeLabel(id: "true", text: "true")
    /// Request text bound, in UTF-8 bytes: a candidate's fields and its span. The
    /// span budget counts content tokens (up to 2046), not bytes, so a span of long
    /// tokens can exceed this bound, and the runtime then refuses the request.
    public static let inputLimit = 64 * 1024
    /// How long a score may wait for admission and run: a judge's first score
    /// compiles its assets, so this is longer than a finder member's 60 s.
    public static let scoreSeconds: TimeInterval = 600

    /// The payload a score request carries in its text.
    struct Payload: Codable, Equatable {
        let template: String
        let variant: String?
        let fields: [String: String]
        let spanText: String
    }

    /// The runtime descriptor for `package`.
    ///
    /// - Throws: `RuntimeFailure.assetMismatch` when a listed file is missing
    ///   or the model package has no receipt; `.unsupportedPackage` when the
    ///   receipt is invalid or its peak is below the package's installed bytes.
    public static func descriptor(package: FactJudgePackage) throws -> ModelPackageDescriptor {
        func asset(_ relative: String, sha256: String) throws -> ModelAsset {
            let url = package.directory.appendingPathComponent(relative)
            guard let size = (try? FileManager.default.attributesOfItem(atPath: url.path))?[.size] as? NSNumber else {
                throw RuntimeFailure.assetMismatch
            }
            return ModelAsset(name: "judge/" + relative, path: url.path, sha256: sha256, bytes: size.int64Value)
        }
        var assets = try package.filesSHA256.sorted { $0.key < $1.key }.map { try asset($0.key, sha256: $0.value) }
        assets.append(try asset(FactJudgePackage.manifestName, sha256: package.identity))
        let installed = try assets.reduce(Int64(0)) { total, asset in
            let (sum, overflow) = total.addingReportingOverflow(asset.bytes)
            guard !overflow else { throw RuntimeFailure.unsupportedPackage }
            return sum
        }
        let peak: Int64
        if package.runtime == nil {
            peak = max(installed, 1)
        } else {
            guard let pin = package.filesSHA256[ModelPackageReceipt.fileName] else { throw RuntimeFailure.assetMismatch }
            // One read: the bytes charged are the bytes checked against the pin.
            guard let data = try? ModelReceiptFile.readBytes(at: ModelPackageReceipt.url(in: package.directory)),
                  SHA256.hash(data: data).map({ String(format: "%02x", $0) }).joined() == pin else {
                throw RuntimeFailure.assetMismatch
            }
            guard let receipt = try? ModelPackageReceipt(data: data) else { throw RuntimeFailure.unsupportedPackage }
            guard receipt.measuredPeakBytes >= installed else { throw RuntimeFailure.unsupportedPackage }
            peak = receipt.measuredPeakBytes
        }
        let draft = ModelPackageDescriptor(packageID: "", checkpointRevision: package.identity, assets: assets,
            // Empty: the manager's asset check requires the tokenizer hash to belong to an asset named for a
            // tokenizer, and the package's files are named by their package paths; each is hashed as an asset.
            tokenizerHash: "", architecture: package.architecture, precision: package.runtime ?? "none",
            backendABI: backendABI, adapterVersion: package.promptFormat, supportedTaskKinds: ["classification"],
            languages: ["en"], inputLimit: inputLimit, outputLimit: 0, installedBytes: installed, estimatedPeakBytes: peak)
        let result = ModelPackageDescriptor(packageID: try draft.derivedPackageID(),
            checkpointRevision: draft.checkpointRevision, assets: draft.assets, tokenizerHash: draft.tokenizerHash,
            architecture: draft.architecture, precision: draft.precision, backendABI: draft.backendABI,
            adapterVersion: draft.adapterVersion, supportedTaskKinds: draft.supportedTaskKinds,
            languages: draft.languages, inputLimit: draft.inputLimit, outputLimit: draft.outputLimit,
            installedBytes: draft.installedBytes, estimatedPeakBytes: draft.estimatedPeakBytes)
        try result.validateIdentity()
        return result
    }
}
