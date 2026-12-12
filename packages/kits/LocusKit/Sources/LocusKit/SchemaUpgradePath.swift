import Foundation
import SubstrateML
import PersistenceKit

/// What `mootx01 upgrade` does with an estate whose LocusKit ledger row
/// carries a given stored version (`LocusKitSchema.upgradePath(storedVersion:)`).
public enum SchemaUpgradePath: Equatable, Sendable {
    /// No ledger row (0): a fresh estate; opening creates the current layout.
    case fresh
    /// Stored version 10, 19, 20, 21, 22, 23 or 24: opening applies the remaining migration hops.
    case upgrade(from: Int)
    /// Already at the current version: nothing to apply.
    case current
    /// Any other version. Newer than this build, or a pre-release development
    /// version (11–18) that only the surgery script moves. Refuse before the
    /// schema is opened, naming the version found.
    case unsupported(found: Int)
}
