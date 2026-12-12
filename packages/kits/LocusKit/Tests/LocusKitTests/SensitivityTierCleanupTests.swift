// SensitivityTierCleanupTests.swift
//
// Undeclared access values (LOCUSKIT_SPEC § FACT_SOURCE_REGRADE, Receiver,
// addKGFact, Tunnels and The ceiling; Upgrade):
// - the public `DrawerStore.addKGFact` refuses a sensitivity raw between the
//   four tiers, a trust raw above ambient (6) and secret with public, naming
//   the field and never the value, and files every tier;
// - the inbound seam refuses a tunnel whose sensitivity is between the tiers,
//   whose trust is undeclared or that is secret and public together
//   (LOCUSKIT_SPEC § FACT_SOURCE_REGRADE, Receiver, Tunnels), and a drawer or fact whose trust is undeclared, writing
//   nothing;
// - the sensitivity ceiling refuses `adjectiveBitmap` sent under another
//   letter case on every table it governs, before the ceiling reads the bitmap;
// - the state field (bits 0-5): `FactSourceRegrade.declaredState` returns nil for
//   an undeclared raw and reads no other bit, and `AccessFieldRepair.fileable`
//   refuses a row whose state raw is undeclared;
// - the upgrade repair counts accepted drawers and facts whose trust is outside
//   3...5 (ruling S-41, `AccessFieldRepair.Counts.acceptedOutsideFloor*`), leaves
//   them out of `total`, and writes only the rows the declared mapping changes.

import Foundation
import Testing
import PersistenceKit
import SubstrateTypes
@testable import LocusKit

@Suite("Sensitivity tier cleanup", .scratchDirectory)
struct SensitivityTierCleanupTests {

    struct Fixture {
        let estate: Estate
        let storage: any Storage
        let url: URL
        let source: Drawer
    }

    func fixture() async throws -> Fixture {
        let url = TestStorage.tempURL()
        let storage = TestStorage.sqlite(url)
        let estate = try await Estate.create(storage: storage, owner: OwnerCredentials(ownerIdentifier: "tier-owner"),
            now: TestInstant.now)
        let source = try await estate.capture(CaptureFrame(content: "Jacke works at Kohler.", channel: .typed,
            room: "tiers", latticeAnchor: LatticeAnchor(udcCode: "004"), addedBy: "test-agent",
            embeddingModelID: "minilm-v6"), now: Date(timeIntervalSince1970: 1_700_000_000))
        return Fixture(estate: estate, storage: storage, url: url, source: source)
    }

    func fact(_ id: String, _ source: Drawer, adjective: Int64) -> KGFact {
        KGFact(id: id, subject: "Jacke", predicate: "works at", object: "Kohler", sourceDrawerID: source.id,
               adjectiveBitmap: adjective, filedAt: Date(timeIntervalSince1970: 1_790_000_000))
    }

    func record(_ storage: any Storage, _ table: String, _ id: String) async throws -> [String: TypedValue] {
        var values = try #require(try await storage.rowStore.query(table: table,
            where: .eq(Column(table: table, name: "id"), .text(id)), orderBy: [], limit: 1, offset: nil).first).values
        for key in values.keys where key.hasPrefix("g_") { values[key] = nil }
        return values
    }

    func bits(_ values: [String: TypedValue]) -> Int64 {
        switch values["adjectiveBitmap"] { case .bitmap(let v)?, .int(let v)?: return v; default: return 0 }
    }
}
