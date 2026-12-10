#if os(macOS) && canImport(CoreAI)
import Foundation
import FactExtractionKit
import ModelRuntimeKit
import Testing
@testable import FactExtractionKitProviders

/// A judge's admission through this kit's registration on the mootai child's
/// host: the package is read again under the library digest the parent sends
/// (FACTEXTRACTIONKIT_SPEC § Models in the mootai child).
@Suite struct FactExtractionHostRegistrationTests {
    private static let load = FactExtractionHostRegistration.registration.load

    /// A judge package on disk and the descriptor the product builds from it
    /// (`FactJudgeRuntime.descriptor`), built under the library digest.
    private static func judgePackage() throws -> (root: URL, descriptor: ModelPackageDescriptor) {
        let root = try FactJudgeStageConformanceTests.package([:])
        let package = try FactJudgePackage(directory: root, templateSHA256: FactJudgeStageConformanceTests.digest)
        return (root, try FactJudgeRuntime.descriptor(package: package))
    }

    /// `descriptor` with `languages` replaced when given, and its packageID either
    /// given or derived from its fields. Derived, the copy is self-consistent, so
    /// `validateAssets` passes on it; given, it names whatever the caller says.
    private static func copy(_ descriptor: ModelPackageDescriptor, languages: Set<String>? = nil,
                             packageID: String? = nil) throws -> ModelPackageDescriptor {
        func build(_ id: String, _ fields: Set<String>) -> ModelPackageDescriptor {
            ModelPackageDescriptor(packageID: id, checkpointRevision: descriptor.checkpointRevision,
                assets: descriptor.assets, tokenizerHash: descriptor.tokenizerHash, architecture: descriptor.architecture,
                precision: descriptor.precision, backendABI: descriptor.backendABI, adapterVersion: descriptor.adapterVersion,
                supportedTaskKinds: descriptor.supportedTaskKinds, languages: fields, inputLimit: descriptor.inputLimit,
                outputLimit: descriptor.outputLimit, installedBytes: descriptor.installedBytes,
                estimatedPeakBytes: descriptor.estimatedPeakBytes)
        }
        let fields = languages ?? descriptor.languages
        return build(try packageID ?? build("", fields).derivedPackageID(), fields)
    }

    /// A digest-admitted judge backend scores every stage fixture candidate like the package judge.
    @Test("a judge package loads through the registration under the template digest it was built with")
    func aJudgePackageLoadsUnderItsDigest() async throws {
        let (root, descriptor) = try Self.judgePackage()
        defer { try? FileManager.default.removeItem(at: root) }
        let loaded = try await Self.load(descriptor, FactJudgeStageConformanceTests.digest)
        #expect(loaded.0 is FactJudgeRuntimeBackend)
        let package = try FactJudgePackage(directory: root, templateSHA256: FactJudgeStageConformanceTests.digest)
        for span in FactJudgeStageConformanceTests.spans {
            for template in span.templates {
                let candidate = FactJudgeCandidate(template: template, variant: nil, fields: [:])
                let payload = FactJudgeRuntime.Payload(template: template, variant: nil, fields: [:], spanText: span.text)
                let encoder = JSONEncoder(); encoder.outputFormatting = [.sortedKeys]
                let request = ClassificationRequest(requestID: UUID(), text: String(decoding: try encoder.encode(payload), as: UTF8.self),
                    labels: [FactJudgeRuntime.trueLabel], multiLabel: true, taskRecipe: FactJudgeRuntime.taskRecipe,
                    limit: 1, deadline: Date().addingTimeInterval(60))
                let response = try await loaded.0.classify(request)
                let score = try #require(response.scores.first).value
                #expect(FactJudgment.local(confidence: score) == (try await package.judge.judge(candidate, spanText: span.text, source: .localOnly)))
            }
        }
    }

    @Test("a judge loaded with no template digest, or with another one, is an unsupported package")
    func aJudgeWithoutItsDigestIsUnsupported() async throws {
        let (root, descriptor) = try Self.judgePackage()
        defer { try? FileManager.default.removeItem(at: root) }
        await #expect(throws: RuntimeFailure.unsupportedPackage) { _ = try await Self.load(descriptor, nil) }
        await #expect(throws: RuntimeFailure.unsupportedPackage) {
            _ = try await Self.load(descriptor, "not-the-library-digest")
        }
    }

    @Test("a judge descriptor whose packageID is changed fails the identity check first, as unsupported")
    func aChangedPackageIDFailsTheIdentityCheck() async throws {
        let (root, descriptor) = try Self.judgePackage()
        defer { try? FileManager.default.removeItem(at: root) }
        let changed = try Self.copy(descriptor, packageID: "changed")
        await #expect(throws: RuntimeFailure.unsupportedPackage) {
            _ = try await Self.load(changed, FactJudgeStageConformanceTests.digest)
        }
    }

    @Test("a self-consistent descriptor that names another judge's package is an asset mismatch")
    func aDescriptorOfAnotherJudgeIsAssetMismatch() async throws {
        let (root, descriptor) = try Self.judgePackage()
        defer { try? FileManager.default.removeItem(at: root) }
        let other = try Self.copy(descriptor, languages: ["fr"])
        await #expect(throws: RuntimeFailure.assetMismatch) {
            _ = try await Self.load(other, FactJudgeStageConformanceTests.digest)
        }
    }
}
#endif
