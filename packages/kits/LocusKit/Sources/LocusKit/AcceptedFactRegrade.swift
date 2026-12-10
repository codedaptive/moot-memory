// AcceptedFactRegrade.swift
//
// The `mootx01 upgrade` backfill that re-grades accepted facts laxer than their source.

import Foundation
import PersistenceKit
import SubstrateTypes

/// The `mootx01 upgrade` step that applies the accepted-facts re-grade once
/// to an estate written before it (LOCUSKIT_SPEC § FACT_SOURCE_REGRADE, Upgrade). An
/// accepted fact can keep laxer access than its source when the source was
/// tightened and no write propagated it; no later write reaches such a fact
/// until the source tightens again. `backfill` demotes each such fact to
/// contested and gives it the stricter of its own access and the source's on
/// each field, with the same two events a live re-grade writes.
public enum AcceptedFactRegrade {
    /// The actor the backfill's events record.
    public static let actor = "mootx01-upgrade"

    /// Demotes every accepted fact of `storage` whose source is stricter on some
    /// access field, in one transaction, and returns how many it demoted. Each
    /// takes the stricter of its own access and the source's on each field
    /// (`FactSourceRegrade.stricter`), so no field widens. A fact its source is
    /// nowhere stricter than stays accepted and is not written. Each demoted
    /// fact's floor is recorded as the stricter of its floor and the access it
    /// held while accepted, on every field (LOCUSKIT_SPEC §
    /// FACT_SOURCE_REGRADE, Floor, Demoted). Active, pending and contested facts are `LaxFactRegrade`'s;
    /// retired facts are not re-graded. Every demoted fact is contested
    /// afterwards, so a second run demotes nothing.
    /// Events are stamped at `now` from the estate's clock
    /// (`EstateClock.estateStamp`), the one its `DrawerStore` stamps
    /// from.
    public static func backfill(storage: any Storage, now: Date) async throws -> Int {
        // Register the LocusKit schema (the upgrade's schema step already
        // applied its ladder, so this is a no-op migration) before the tables
        // are read.
        try await storage.open(schema: LocusKitSchema.schema)
        return try await storage.transaction(isolation: .serializable) { txn in
            let estate = try await FactSourceRegrade.estateIdentity(rows: txn.rowStore)
            let facts = try await txn.rowStore.query(table: "kg_facts", where: nil,
                orderBy: [OrderClause(column: Column(table: "kg_facts", name: "id"), direction: .ascending)],
                limit: nil, offset: nil)
                .filter { FactSourceRegrade.isAccepted(FactSourceRegrade.int64($0["adjectiveBitmap"])) }
            var demoted = 0
            for fact in facts {
                let sourceID = LocusID.storageText(fact["sourceDrawerID"]) ?? ""
                guard !sourceID.isEmpty, let source = try await LocusID.preferredRow(table: "drawers", id: sourceID, rows: txn.rowStore) else { continue }
                let outcome = try await FactSourceRegrade.writeAccepted(fact: fact, source: source,
                    sourceID: sourceID, rows: txn.rowStore, auditLog: txn.auditLog, estateUuid: estate.uuid,
                    actor: actor, stamp: { try EstateClock.estateStamp(estateText: estate.raw, now: now) })
                if outcome == .demoted { demoted += 1 }
            }
            return demoted
        }
    }
}
