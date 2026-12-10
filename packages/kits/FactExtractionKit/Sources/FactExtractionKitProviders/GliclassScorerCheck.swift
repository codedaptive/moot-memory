import Foundation
import ModelRuntimeKit

/// The scorer head a GLiClass finder member's `config.json` names. The Core
/// AI graph carries no cross-attention scorer, so a member whose config sets
/// `scorer_type` `cross-attn` is refused, as the Rust port refuses it
/// (FACTEXTRACTIONKIT_SPEC § GLiClass runtime).
enum GliclassScorerCheck {
    static let configFileName = "config.json"

    private struct Config: Decodable {
        let scorerType: String?
        enum CodingKeys: String, CodingKey { case scorerType = "scorer_type" }
    }

    /// The `config.json` asset `descriptor` lists, by file name, or nil when
    /// it lists none.
    static func config(_ descriptor: ModelPackageDescriptor) -> URL? {
        descriptor.assets.map { URL(fileURLWithPath: $0.path) }.first { $0.lastPathComponent == configFileName }
    }

    /// Refuses the member whose `config` sets a cross-attention scorer.
    ///
    /// - Throws: `RuntimeFailure.unsupportedPackage` when `config` names
    ///   `cross-attn` or cannot be read as a JSON object.
    static func check(config: URL) throws {
        let scorerType: String?
        do { scorerType = try JSONDecoder().decode(Config.self, from: Data(contentsOf: config)).scorerType }
        catch { throw RuntimeFailure.unsupportedPackage }
        guard scorerType != "cross-attn" else { throw RuntimeFailure.unsupportedPackage }
    }
}
