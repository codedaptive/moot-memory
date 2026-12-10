import Foundation
import Testing
import PersistenceKit
import PersistenceKitSQLite
@testable import LocusKit

/// The kg_facts identity backfill.
///
/// Two legs:
///   1. Schema: a schema-10 estate whose `kg_facts` table lacks
///      `addedBy`/`foreignSourceKey`/`foreignRecordID` gains them through
///      the 10 → 19 ladder entry when the backfill opens it.
///   2. Classification: every legacy `sourceDrawerID` shape lands in its
///      own column under the exactly-one-match rule; ambiguous values
///      stay put and are counted; a second run changes nothing.
///
/// The foreign-key resolver here is a test double keyed to fixed UUIDs —
/// LocusKit tests cannot (and must not) import VaultKit. The REAL
/// resolver (`DrawerMapping.lineageID(forStableSourceKey:)`) is injected
/// by `mootx01 upgrade` and exercised end-to-end by VaultKit's
/// `PalaceReimportAfterBackfillTests`.
@Suite("KGFactIdentityBackfillTests", .scratchDirectory)
struct KGFactIdentityBackfillTests {

    // MARK: - Fixture helpers

    func t(_ epoch: TimeInterval) -> Date {
        Date(timeIntervalSince1970: epoch)
    }

    func makeTempURL() -> URL {
        let name = "locuskit-kgbackfill-test-\(UUID().uuidString).sqlite"
        return TestScratch.directory
            .appendingPathComponent(name)
    }

    /// A resolver that never matches anything — for tests with no
    /// foreign-key class in play.
    static let nullResolver: @Sendable (String) -> UUID = { _ in
        UUID(uuid: (0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0))
    }

    /// The lineage the fake resolver mints for the one palace key the
    /// tests use — the estate-side drawer carries it, so rule B resolves.
    static let palaceLineage = UUID(uuidString: "AAAAAAAA-BBBB-CCCC-DDDD-EEEEEEEEEEEE")!

    static let palaceResolver: @Sendable (String) -> UUID = { key in
        key == "drawer_alpha_0001" ? palaceLineage : nullResolver(key)
    }
}
