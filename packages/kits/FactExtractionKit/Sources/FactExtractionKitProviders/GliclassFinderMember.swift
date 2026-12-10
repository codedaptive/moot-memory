import FactExtractionKit
import Foundation
import ModelRuntimeKit

/// `member_manifest.json` of a GLiClass finder member: one subdirectory of a
/// `kgf-finders-v2` package holding a fine-tuned GLiClass over one finder's
/// labels, beside its model files (`selector.aimodel` and `tokenizer.json` for
/// `gliclass-coreai`). The Rust twin is `GliclassMemberManifest` in
/// `rust-providers/src/gliclass_member.rs`; the shared vector is
/// `Tests/Conformance/kgf_finders_v2.json`, section `package`.
///
/// The member is valid only when `schema_version` is 2, `architecture` is
/// `gliclass-finder-member-v1`, `runtime` is the loading port's
/// (`gliclass-coreai` in Swift), `labels` is non-empty and strictly sorted,
/// `max_labels` equals the label count, `sequence_length` and `temperature`
/// are positive, and the required `class_token_pooling` is `first` or `average`.
/// `FactFinderPackage` also requires the labels to equal its finder's. The
/// runtime reads the shape from this file (`GliclassRuntimeShape.forPackage`)
/// and divides each logit by the temperature before the sigmoid, so the
/// probabilities are calibrated.
public struct GliclassMemberManifest: Decodable, Sendable {
    /// The architecture identifying a GLiClass finder member.
    public static let architectureName = "gliclass-finder-member-v1"
    /// The member manifest's file name, in GLiClass and Arctic members alike.
    public static let fileName = "member_manifest.json"
    /// The required member schema version, 2.
    public let schemaVersion: Int
    /// The declared member architecture.
    public let architecture: String
    /// The loading port's runtime identifier.
    public let runtime: String
    /// The member's non-empty, strictly sorted label vocabulary.
    public let labels: [String]
    /// The exported label capacity, equal to the label count.
    public let maxLabels: Int
    /// The positive token capacity of each window.
    public let sequenceLength: Int
    /// The finite, positive divisor applied to logits before sigmoid.
    public let temperature: Double
    /// The explicitly declared pooling operation for each label span.
    public let classTokenPooling: GliclassClassTokenPooling
    enum CodingKeys: String, CodingKey {
        case schemaVersion = "schema_version", architecture, runtime, labels
        case maxLabels = "max_labels", sequenceLength = "sequence_length", temperature
        case classTokenPooling = "class_token_pooling"
    }

    /// Reads and validates `directory/member_manifest.json`.
    ///
    /// - Parameter runtime: the runtime this port loads, `gliclass-coreai`.
    /// - Throws: `FactExtractionError.invalidRequest` ("invalid GLiClass finder
    ///   member") when the file is unreadable or any rule fails.
    public init(directory: URL, runtime expected: String) throws {
        let refusal = FactExtractionError.invalidRequest("invalid GLiClass finder member")
        do {
            self = try JSONDecoder().decode(Self.self, from: Data(contentsOf: directory.appendingPathComponent(Self.fileName)))
        } catch { throw refusal }
        guard schemaVersion == 2, architecture == Self.architectureName, runtime == expected,
              !labels.isEmpty, zip(labels, labels.dropFirst()).allSatisfy({ $0 < $1 }),
              maxLabels == labels.count, sequenceLength > 0, temperature.isFinite, temperature > 0
        else { throw refusal }
    }

    /// The runtime shape this member states.
    public var shape: GliclassRuntimeShape {
        GliclassRuntimeShape(labelCapacity: maxLabels, sequenceLength: sequenceLength, temperature: temperature, classTokenPooling: classTokenPooling)
    }
}
