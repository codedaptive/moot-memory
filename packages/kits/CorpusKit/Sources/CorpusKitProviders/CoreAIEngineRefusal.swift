#if canImport(OSLog) && canImport(Darwin)
import Foundation

/// A Core AI compile that met a Neural Engine refusal: the compile was
/// discarded and its cache entry removed. A refused engine rung: the caller's
/// compute ladder loads the next unit (the encoders also re-attempt the engine
/// later; the fact chain loads afresh from its preferred unit on its next load).
public struct CoreAIEngineRefusal: Error, Sendable, Equatable, CustomStringConvertible {
    /// The `.aimodel` whose compile was refused.
    public let asset: String
    /// The log line that showed the refusal.
    public let evidence: String
    /// The compiled cache entries removed (0 when none was written yet).
    public let removedEntries: Int

    public init(asset: String, evidence: String, removedEntries: Int) {
        self.asset = asset
        self.evidence = evidence
        self.removedEntries = removedEntries
    }

    /// Says "transient", the word Core AI's own engine refusals carry, so a
    /// caller that retries a transient refusal (the encoders' load policy)
    /// treats this one the same way.
    public var description: String {
        "the Neural Engine refused the compile of \(asset) (transient; retry later): \(evidence); "
            + "the compile was discarded and \(removedEntries) compiled cache entries removed"
    }
}
#endif
