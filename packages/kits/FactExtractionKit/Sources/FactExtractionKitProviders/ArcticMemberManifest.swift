import Foundation
import FactExtractionKit
import ModelRuntimeKit

/// `member_manifest.json` of an Arctic finder member: one subdirectory of a
/// `kgf-finders-v2` package holding an Arctic CLS selector whose only head is
/// `categories`, over one finder's labels, beside its model files
/// (`selector.aimodel` and `vocab.txt` or `tokenizer.json` for CoreAI). There are no variant
/// heads, because the finders' library is flattened. The Rust twin is
/// `ArcticMemberManifest` in `rust-providers/src/arctic_selector.rs`.
///
/// Schema 1 uses `[512]`; schema 2 requires `sequence_lengths`, a non-empty,
/// strictly increasing list of integer literals, each at least 3. Valid only
/// when `architecture` is `arctic-finder-member-v1`, `heads` is exactly one
/// multilabel `categories` head with non-empty, distinct, non-empty labels,
/// `head_hidden_size` is at least 1, and `temperature` is positive. The runtime
/// divides each logit by the temperature before the sigmoid, so the
/// probabilities are calibrated. `FactFinderPackage` also requires the labels
/// to equal its finder's and the largest length to cover its span budget.
public struct ArcticMemberManifest: Decodable, Sendable {
    public static let architectureName = "arctic-finder-member-v1"
    /// The member manifest's file name, the same in GLiClass and Arctic members.
    public static let fileName = GliclassMemberManifest.fileName
    public let schemaVersion: Int
    public let architecture: String
    public let heads: [String: ArcticSelectorManifest.Head]
    public let headHiddenSize: Int
    public let temperature: Double
    /// The effective graph sizes: schema 1 always uses `[512]`.
    public let sequenceLengths: [Int]
    enum CodingKeys: String, CodingKey {
        case schemaVersion = "schema_version", architecture, heads, headHiddenSize = "head_hidden_size", temperature
        case sequenceLengths = "sequence_lengths"
    }

    public init(from decoder: Decoder) throws {
        let values = try decoder.container(keyedBy: CodingKeys.self)
        schemaVersion = try values.decode(Int.self, forKey: .schemaVersion)
        architecture = try values.decode(String.self, forKey: .architecture)
        heads = try values.decode([String: ArcticSelectorManifest.Head].self, forKey: .heads)
        headHiddenSize = try values.decode(Int.self, forKey: .headHiddenSize)
        temperature = try values.decode(Double.self, forKey: .temperature)
        // Schema 1 ignores this key, including values that are not arrays.
        sequenceLengths = schemaVersion == 1 ? [512] : try values.decode([Int].self, forKey: .sequenceLengths)
    }

    /// Reads and validates `directory/member_manifest.json`.
    ///
    /// - Throws: `FactExtractionError.invalidRequest` ("invalid Arctic finder
    ///   member") when the file is unreadable or any rule fails.
    public init(directory: URL) throws {
        let refusal = FactExtractionError.invalidRequest("invalid Arctic finder member")
        do {
            let bytes = try Data(contentsOf: directory.appendingPathComponent(Self.fileName))
            self = try JSONDecoder().decode(Self.self, from: bytes)
            if schemaVersion == 2 {
                // JSONDecoder accepts integral floats as Int; the member's size list requires literal integers.
                guard let object = try JSONSerialization.jsonObject(with: bytes) as? [String: Any],
                      let lengths = object["sequence_lengths"] as? [NSNumber],
                      lengths.allSatisfy({ JSONIntegerLiteral.int64($0) != nil }) else { throw refusal }
            }
        } catch { throw refusal }
        guard [1, 2].contains(schemaVersion), !sequenceLengths.isEmpty,
              sequenceLengths.allSatisfy({ $0 >= 3 }),
              zip(sequenceLengths, sequenceLengths.dropFirst()).allSatisfy({ $0 < $1 }),
              architecture == Self.architectureName, Array(heads.keys) == ["categories"],
              let head = heads["categories"], head.kind == "multilabel", !head.labels.isEmpty,
              Set(head.labels).count == head.labels.count, head.labels.allSatisfy({ !$0.isEmpty }),
              headHiddenSize >= 1, temperature.isFinite, temperature > 0
        else { throw refusal }
    }

    /// The categories head's labels, in head order.
    public var labels: [String] { heads["categories"]!.labels }
    /// The runtime labels: `categories/<label>` ids, as the backend names them.
    public var routingLabels: [RuntimeLabel] { labels.map { .init(id: "categories/" + $0, text: $0) } }
}
