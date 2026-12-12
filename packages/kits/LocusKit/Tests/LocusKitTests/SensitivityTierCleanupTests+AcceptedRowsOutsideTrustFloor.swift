// SensitivityTierCleanupTests+AcceptedRowsOutsideTrustFloor.swift
//
// Accepted rows outside the trust floor (ruling S-41), part of SensitivityTierCleanupTests.

import Foundation
import Testing
import PersistenceKit
import SubstrateTypes
@testable import LocusKit

extension SensitivityTierCleanupTests {

    // MARK: - Accepted rows outside the trust floor (ruling S-41)

    @Test("the repair counts accepted drawers and facts whose trust is outside 3...5 (S-41) without adding them to total, rewrites only the trust-7 rows, to trust 6, and a second run writes nothing")
    func acceptedRowsOutsideTheFloorAreCountedNotRewritten() async throws {
        let f = try await fixture()
        let store = await f.estate.store
        let now = Date(timeIntervalSince1970: 1_790_000_000)
        // State raws (bits 0-5): accepted 3, active 0. Sensitivity (normal) and
        // exportability (private) are 0 on every row, so only trust decides.
        let accepted = Int64(State.accepted.rawValue)
        let active = Int64(State.active.rawValue)
        // The filing gate refuses accepted state and trust 7, so each drawer is
        // captured active and its bitmap written directly afterwards.
        func captureDrawer(_ content: String, adjective: Int64) async throws -> String {
            let captured = try await f.estate.capture(CaptureFrame(content: content, channel: .typed,
                room: "tiers", latticeAnchor: LatticeAnchor(udcCode: "004"), addedBy: "test-agent",
                embeddingModelID: "minilm-v6"), now: now)
            _ = try await f.storage.rowStore.update(table: "drawers", values: ["adjectiveBitmap": .bitmap(adjective)],
                where: .eq(Column(table: "drawers", name: "id"), .text(captured.id)))
            return captured.id
        }
        let accepted6 = try await captureDrawer("accepted at trust six", adjective: accepted | 6 << 18)
        let accepted7 = try await captureDrawer("accepted at trust seven", adjective: accepted | 7 << 18)
        let accepted1 = try await captureDrawer("accepted at trust one", adjective: accepted | 1 << 18)
        let accepted4 = try await captureDrawer("accepted at trust four", adjective: accepted | 4 << 18)
        let active6 = try await captureDrawer("active at trust six", adjective: active | 6 << 18)
        // Trust 3 and 5 are the floor's edges: inside 3...5, so neither is counted.
        let accepted3 = try await captureDrawer("accepted at trust three", adjective: accepted | 3 << 18)
        let accepted5 = try await captureDrawer("accepted at trust five", adjective: accepted | 5 << 18)
        // Facts are filed active at trust 0, then their bitmaps are written directly.
        let fact6 = "00000000-0000-4000-8000-0000000fe001"
        let fact7 = "00000000-0000-4000-8000-0000000fe002"
        for (id, adjective) in [(fact6, accepted | 6 << 18), (fact7, accepted | 7 << 18)] {
            try await store.addKGFact(fact(id, f.source, adjective: 0))
            _ = try await f.storage.rowStore.update(table: "kg_facts", values: ["adjectiveBitmap": .bitmap(adjective)],
                where: .eq(Column(table: "kg_facts", name: "id"), .text(id)))
        }
        // A tunnel is filed active, then its bitmap is written directly. Trust 6
        // is declared, so the repair neither counts nor rewrites it.
        let tunnel6 = "tier-accepted-tunnel"
        try await f.estate.store.addTunnel(Tunnel(id: tunnel6, sourceWing: "w", sourceRoom: "r",
            targetWing: "w", targetRoom: "r2", label: "references", addedBy: "test-agent",
            filedAt: Date(timeIntervalSince1970: 1_790_000_000)))
        _ = try await f.storage.rowStore.update(table: "tunnels", values: ["adjectiveBitmap": .bitmap(accepted | 6 << 18)],
            where: .eq(Column(table: "tunnels", name: "id"), .text(tunnel6)))
        // Every row the test writes or must leave alone, keyed by table and id.
        let drawerIDs = [f.source.id, accepted6, accepted7, accepted1, accepted4, accepted3, accepted5, active6]
        let factIDs = [fact6, fact7]
        let tunnelIDs = [tunnel6]
        func snapshot() async throws -> [String: [String: TypedValue]] {
            var rows: [String: [String: TypedValue]] = [:]
            for id in drawerIDs { rows["drawers:\(id)"] = try await record(f.storage, "drawers", id) }
            for id in factIDs { rows["kg_facts:\(id)"] = try await record(f.storage, "kg_facts", id) }
            for id in tunnelIDs { rows["tunnels:\(id)"] = try await record(f.storage, "tunnels", id) }
            return rows
        }
        let before = try await snapshot()

        // Run 1. The S-41 counts see accepted drawers at trust 1, 6 and 7 and
        // facts at trust 6 and 7. Trust 1 is declared, so it is counted but not
        // written or included in forbiddenCombinations. Trust 3, 4 and 5 are
        // inside the floor, and active rows are not accepted: none is counted.
        // The accepted tunnel at trust 6 is neither counted nor rewritten.
        let first = try await AccessFieldRepair.backfill(storage: f.storage, now: now)
        #expect(first.acceptedOutsideFloorDrawers == 3, "accepted drawers at trust 1, 6 and 7")
        #expect(first.acceptedOutsideFloorFacts == 2, "accepted facts at trust 6 and 7")
        #expect(first.drawers == 1, "only the trust-7 drawer is rewritten")
        #expect(first.kgFacts == 1, "only the trust-7 fact is rewritten")
        #expect(first.tunnels == 0, "no tunnel is rewritten")
        #expect(first.total == 2, "the S-41 counts are not in total")
        #expect(first.forbiddenCombinations == 2, "each rewritten row is accepted at trust 6, which fails S-1")
        #expect(bits(try await record(f.storage, "drawers", accepted7)) == accepted | 6 << 18,
                "the trust-7 drawer is now trust 6")
        #expect(bits(try await record(f.storage, "kg_facts", fact7)) == accepted | 6 << 18,
                "the trust-7 fact is now trust 6")
        let afterFirst = try await snapshot()
        // Every other row, including trust 1, trust 6, trust 3, 4, 5, active and
        // the accepted tunnel, is byte-identical to its state before the run.
        for key in before.keys.sorted() where key != "drawers:\(accepted7)" && key != "kg_facts:\(fact7)" {
            #expect(afterFirst[key] == before[key], "\(key): not written")
        }

        // Run 2. The rows still accepted at trust 1 and 6 are counted again,
        // and no row is rewritten, so every count that means a write is zero.
        let second = try await AccessFieldRepair.backfill(storage: f.storage, now: now)
        #expect(second.drawers == 0, "run 2 rewrites no drawer")
        #expect(second.kgFacts == 0, "run 2 rewrites no fact")
        #expect(second.tunnels == 0, "run 2 rewrites no tunnel")
        #expect(second.total == 0, "run 2 writes no row")
        #expect(second.forbiddenCombinations == 0, "run 2 writes no row that fails a combination")
        #expect(second.acceptedOutsideFloorDrawers == 3, "the trust-1 drawer and both trust-6 drawers")
        #expect(second.acceptedOutsideFloorFacts == 2, "the trust-6 fact and the rewritten trust-6 fact")
        #expect(try await snapshot() == afterFirst, "run 2 leaves every row as run 1 left it")
    }

    @Test("the repair does not count undeclared state raws 7, 20 and 35 as accepted (S-41), writes nothing, and leaves every row unchanged")
    func anUndeclaredStateIsNotCountedAsAccepted() async throws {
        let storage = TestStorage.sqlite(TestStorage.tempURL())
        let now = Date(timeIntervalSince1970: 1_790_000_000)
        let estate = try await Estate.create(storage: storage, owner: OwnerCredentials(ownerIdentifier: "tier-owner"),
            now: now)
        var ids: [String] = []
        for raw in [Int64(7), 20, 35] {
            let drawer = try await estate.capture(CaptureFrame(content: "undeclared state \(raw)", channel: .typed,
                room: "tiers", latticeAnchor: LatticeAnchor(udcCode: "004"), addedBy: "test-agent",
                embeddingModelID: "minilm-v6"), now: now)
            // Raws 7 and 35 share accepted's low two bits, but neither names a
            // declared state. Trust 6 and the access fields are declared, so
            // there is no repair write even though trust is outside the floor.
            _ = try await storage.rowStore.update(table: "drawers", values: ["adjectiveBitmap": .bitmap(raw | 6 << 18)],
                where: .eq(Column(table: "drawers", name: "id"), .text(drawer.id)))
            ids.append(drawer.id)
        }
        var before: [String: [String: TypedValue]] = [:]
        for id in ids { before[id] = try await record(storage, "drawers", id) }

        let counts = try await AccessFieldRepair.backfill(storage: storage, now: now)
        #expect(counts.acceptedOutsideFloorDrawers == 0, "no undeclared state is counted as accepted")
        #expect(counts.acceptedOutsideFloorFacts == 0, "no undeclared state is counted as accepted")
        #expect(counts.total == 0, "no such row is written")
        for id in ids {
            #expect(try await record(storage, "drawers", id) == before[id], "every drawer is as it was")
        }
    }
}
