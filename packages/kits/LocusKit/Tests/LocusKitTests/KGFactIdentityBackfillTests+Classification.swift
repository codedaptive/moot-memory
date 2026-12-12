// KGFactIdentityBackfillTests+Classification.swift
// KGFactIdentityBackfillTests: leg 2, every legacy sourceDrawerID class lands in its own column, and a second run is idempotent.

import Foundation
import Testing
import PersistenceKit
import PersistenceKitSQLite
@testable import LocusKit

extension KGFactIdentityBackfillTests {
    // MARK: - Leg 2: classification

    /// One estate carrying every legacy `sourceDrawerID` shape at once. Also
    /// proves idempotence: the second run scans only the unclassifiable leftover
    /// and changes nothing.
    @Test("every class lands in its own column; second run changes nothing")
    func everyClassLandsInItsOwnColumnAndSecondRunIsIdempotent() async throws {
        let url = makeTempURL()
        let storage = TestStorage.sqlite(url)
        let store = try await DrawerStore(storage: storage, now: TestInstant.now)

        // A real local anchor drawer with nonzero bitmaps, the inheritance
        // source for migrated facts.
        // Elevated sensitivity lives at bits 6–11 of the adjective bitmap
        // (scale-gapped raw 16); the write gate rejects any illegal field
        // value, so the composition matters.
        let anchorAdjective = Int64(AdjectiveSensitivity.elevated.rawValue) << 6
        let anchorID = TestStorage.tid("anchor-drawer")
        try await store.addDrawer(Drawer(
            id: anchorID, content: "anchor", parentNodeId: "test-parent",
            addedBy: "bilby", filedAt: t(1_000),
            embeddingModelID: "test-v1",
            provenance: 5, adjectiveBitmap: anchorAdjective), now: TestInstant.now)
        // The imported drawer a palace key resolves to (rule B evidence).
        try await store.addDrawer(Drawer(
            id: TestStorage.tid("imported-drawer"), content: "imported",
            parentNodeId: "test-parent", addedBy: "bilby", filedAt: t(1_001),
            embeddingModelID: "test-v1",
            lineageID: Self.palaceLineage), now: TestInstant.now)

        func fact(_ id: String, subject: String = "s", predicate: String = "p",
                  object: String = "o", source: String) -> KGFact {
            KGFact(id: id, subject: subject, predicate: predicate,
                   object: object, sourceDrawerID: source,
                   filedAt: t(1_700_000_000))
        }
        // Host identities — one per compiled-in value.
        try await store.addKGFact(fact("f-moot", source: "mootx01"))
        try await store.addKGFact(fact("f-aria", source: "aria-mcp-server"))
        try await store.addKGFact(fact("f-aria-old", source: "aria-mcp"))
        try await store.addKGFact(fact("f-gw", source: "Gateway"))
        // Foreign palace key.
        try await store.addKGFact(fact("f-palace", source: "drawer_alpha_0001"))
        // Triple id: main fact plus its temporal sibling, both carrying the
        // triple's own id.
        try await store.addKGFact(fact("f-triple", source: "t_fleet_0001"))
        try await store.addKGFact(fact(
            "f-triple-temporal", subject: "t_fleet_0001",
            predicate: "temporal:valid_from", object: "2020-01-01",
            source: "t_fleet_0001"))
        // Genuine local anchor with all-zero bitmaps.
        try await store.addKGFact(fact("f-local", source: anchorID))
        // Unclassifiable: matches no rule.
        try await store.addKGFact(fact("f-mystery", source: "mystery-999"))

        let report = try await KGFactIdentityBackfill.run(
            storage: storage, resolveForeignKey: Self.palaceResolver, now: TestInstant.now)

        #expect(report.scanned == 9)
        #expect(report.hostIdentities == 4)
        #expect(report.foreignPalaceKeys == 1)
        #expect(report.tripleIDs == 2)
        #expect(report.localDrawerIDs == 1)
        #expect(report.inheritanceApplied == 1)
        #expect(report.unclassified == 1)

        // Column placement per class.
        for id in ["f-moot", "f-aria", "f-aria-old", "f-gw"] {
            let f = try #require(try await store.getKGFact(id: id))
            #expect(!f.addedBy.isEmpty && f.sourceDrawerID.isEmpty)
        }
        let palace = try #require(try await store.getKGFact(id: "f-palace"))
        #expect(palace.foreignSourceKey == "drawer_alpha_0001")
        #expect(palace.sourceDrawerID.isEmpty)
        let triple = try #require(try await store.getKGFact(id: "f-triple"))
        #expect(triple.foreignRecordID == "t_fleet_0001")
        #expect(triple.sourceDrawerID.isEmpty)
        // Local anchor kept, sensitivity inherited from the drawer.
        let local = try #require(try await store.getKGFact(id: "f-local"))
        #expect(local.sourceDrawerID == anchorID)
        #expect(local.adjectiveBitmap == anchorAdjective)
        #expect(local.provenanceBitmap == 5)
        // Unclassifiable untouched.
        let mystery = try #require(try await store.getKGFact(id: "f-mystery"))
        #expect(mystery.sourceDrawerID == "mystery-999")
        #expect(mystery.addedBy.isEmpty && mystery.foreignSourceKey.isEmpty
            && mystery.foreignRecordID.isEmpty)

        // Second run: moved rows have left the scan set; what remains is
        // the local anchor (kept by design, inheritance already applied
        // so it does not fire again) and the mystery row. Nothing changes.
        let before = try await store.allKGFactsIncludingRetired()
        let second = try await KGFactIdentityBackfill.run(
            storage: storage, resolveForeignKey: Self.palaceResolver, now: TestInstant.now)
        #expect(second.scanned == 2)
        #expect(second.localDrawerIDs == 1)
        #expect(second.unclassified == 1)
        #expect(second.hostIdentities == 0 && second.foreignPalaceKeys == 0
            && second.tripleIDs == 0 && second.inheritanceApplied == 0)
        let after = try await store.allKGFactsIncludingRetired()
        #expect(after == before, "a second run must change nothing")
        await storage.close()
    }
}
