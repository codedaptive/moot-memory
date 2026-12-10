import Foundation
import PersistenceKit

/// Per-class row counts from one backfill run: the audit trail of the upgrade.
/// Every scanned row lands in exactly one bucket (`localDrawerIDs`,
/// `hostIdentities`, `foreignPalaceKeys`, `tripleIDs`, or `unclassified`);
/// `inheritanceApplied` is a subset annotation on `localDrawerIDs`, not
/// a bucket.
public struct KGFactIdentityBackfillReport: Sendable, Equatable {
    /// Rows whose `sourceDrawerID` was non-empty (the scan set).
    public var scanned: Int = 0
    /// Class A: the value resolves against this estate's `drawers.id` —
    /// a genuine local anchor, left exactly where it is.
    public var localDrawerIDs: Int = 0
    /// Class-A rows whose all-zero bitmaps were backfilled with the source
    /// drawer's `adjectiveBitmap`/`provenance` (the sensitivity-inheritance
    /// rule, applied retroactively).
    public var inheritanceApplied: Int = 0
    /// Class D: a known MCP host identity, moved to `addedBy`.
    public var hostIdentities: Int = 0
    /// Class B: a foreign palace stable source key, moved to
    /// `foreignSourceKey`.
    public var foreignPalaceKeys: Int = 0
    /// Class C: an imported triple's own id, moved to `foreignRecordID`.
    public var tripleIDs: Int = 0
    /// Zero rules matched, more than one rule matched, or the target
    /// column was unexpectedly occupied — left in place, counted.
    public var unclassified: Int = 0

    public init() {}
}
