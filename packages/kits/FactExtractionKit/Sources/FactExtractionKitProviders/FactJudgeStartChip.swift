import FactExtractionKit
import Foundation

/// A model judge manifest's optional `start_chip`, read for every model judge
/// (the stub does not read it). The Core AI cross-encoder loads prefer it on
/// the compute ladder (`ModelComputeUnit.fallbackOrder`; a process that starts
/// the cross-encoder judge GPU-first moves a `neural_engine` preference to the
/// GPU); the Bonsai judges check it but load on their own unit.
/// `gpu`, `neural_engine` or `cpu`; absent means `neural_engine`. The wire
/// spellings are matched one by one rather than through
/// `FactComputeUnit(rawValue:)`, whose engine spelling is `neural-engine`,
/// so the manifest admits exactly these three strings (S-644).
enum FactJudgeStartChip {
    /// The manifest's preferred unit, read from the manifest bytes.
    ///
    /// - Throws: `FactExtractionError.invalidRequest("judge manifest is
    ///   invalid")` when the bytes are not a JSON object, and
    ///   `invalidRequest("judge manifest start_chip must be gpu, neural_engine
    ///   or cpu")` when `start_chip` is present and is any other value,
    ///   including `null`, a number, a boolean, an array or an object.
    static func preferredUnit(manifest: Data) throws -> FactComputeUnit {
        guard let root = (try? JSONSerialization.jsonObject(with: manifest)) as? [String: Any] else {
            throw FactExtractionError.invalidRequest("judge manifest is invalid")
        }
        guard let raw = root["start_chip"] else { return .neuralEngine }
        switch raw as? String {
        case "gpu": return .gpu
        case "neural_engine": return .neuralEngine
        case "cpu": return .cpu
        default: throw FactExtractionError.invalidRequest("judge manifest start_chip must be gpu, neural_engine or cpu")
        }
    }
}
