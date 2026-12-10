import Foundation
import os
import PersistenceKit
import SubstrateKernel
import SubstrateLib
import SubstrateTypes

/// The `mootx01 upgrade` step that re-grades lax facts once, raising and never
/// loosening their access, on an estate written before the filed-access floor
/// (LOCUSKIT_SPEC § FACT_SOURCE_REGRADE, Upgrade).
public enum LaxFactRegrade {
    /// The actor the repair's events record.
    public static let actor = "mootx01-upgrade"

    /// Repairs active, pending and contested facts of `storage` in one
    /// transaction, re-grading those whose source is held and marking stored
    /// whole floors whose source is empty or absent. Returns how many it wrote, how
    /// many of those had their floor read against the source today, and how
    /// many had a floor field cleared by the source's audit trail, with those
    /// fields summed (`Counts`). For a held source, each field
    /// becomes the stricter of the fact's own, its filed-access floor and its
    /// source's (`FactSourceRegrade.stricter`), so nothing loosens; the floor
    /// is recorded on each written fact.
    /// - **The floor is read against the source at filing time (LOCUSKIT_SPEC §
    ///   FACT_SOURCE_REGRADE, Upgrade).** A source the user relaxed after filing would otherwise make
    ///   a fact filed at its source's access read as filed stricter. The
    ///   source's access is taken from its audit trail as it stood at the
    ///   fact's `filedAt` (`FactSourceRegrade.sourceAccess(at:trail:today:)`),
    ///   and from the source row today when the trail does not give the
    ///   source's access at filing (it returned nil) or `filedAt` does not read
    ///   (`Counts.fellBack`; the event reason carries
    ///   `FactSourceRegrade.floorReadTodayNote`).
    /// - **A field the trail clears is noted (LOCUSKIT_SPEC §
    ///   FACT_SOURCE_REGRADE, Upgrade).** When the
    ///   floor read at filing leaves unfloored a field the reading against the
    ///   source today would have floored, the event reason carries
    ///   `FactSourceRegrade.trailClearedNote(_:)` naming those fields, and the
    ///   fact is counted (`Counts.trailCleared`, `Counts.trailClearedFields`).
    /// - **An unrecorded floor.** No write has moved such a
    ///   fact's access since filing, so its floor is the fields it holds
    ///   stricter than its source at filing time
    ///   (`FactSourceRegrade.stricterFields(_:than:)`; LOCUSKIT_SPEC §
    ///   FACT_SOURCE_REGRADE, Floor), and a
    ///   fact laxer than its source today is tightened to it. When that floor
    ///   differs from the one the fact reads against its source today, it is
    ///   recorded in this write, so no later re-grade reads it against a later
    ///   source.
    /// - **A recorded floor (LOCUSKIT_SPEC § FACT_SOURCE_REGRADE, Upgrade).** It is the access the fact held
    ///   at its first re-grade, which no earlier write had moved, so it is
    ///   re-derived per field as the fields it holds stricter than the source at
    ///   filing time, and a fact whose recorded floor alone changes is written
    ///   too, with `FactSourceRegrade.floorRecordedReason`. Every floor it writes
    ///   carries bit 36 (per field), so it is re-derived once and never again; a
    ///   floor already carrying bit 36 is never re-derived. A fact whose audit
    ///   history holds a demotion event (`FactSourceRegrade.demotionVerb`) keeps
    ///   its floor whole, or, demoted with none recorded, takes its whole access:
    ///   it is the access it held while accepted (LOCUSKIT_SPEC §
    ///   FACT_SOURCE_REGRADE, Upgrade). A floor that
    ///   falls back to the source today cannot tell a field filed under a
    ///   stricter source from one that arrived stricter, so a fact held above a
    ///   source relaxed since stays held there.
    ///
    /// - **An empty or absent source.** A recorded whole floor (bit 17 set,
    ///   bit 36 clear) gains only bit 36. Its stored payload is retained without
    ///   derivation or normalization, even for undeclared floor raws or an I-22
    ///   floor pair; the adjective and every other column are unchanged. An
    ///   unrecorded or already marked floor is left unwritten. These marks count
    ///   only in `Counts.regraded`, never in the source-reading counts.
    ///
    /// One `regradeFromSource` event per written fact, actor `actor`. Accepted
    /// facts are `AcceptedFactRegrade`'s; retired facts are not re-graded.
    /// Every source-held written fact is at the stricter of its floor and its
    /// source afterwards. Every written fact carries bit 36, so a second run
    /// writes nothing. Events
    /// are stamped at `now` from the estate's clock
    /// (`EstateClock.estateStamp`), the one its `DrawerStore` and the
    /// accepted-fact backfill run beside it stamp from, so no two of their
    /// stamps tie.
    public static func backfill(storage: any Storage, now: Date) async throws -> Counts {
        // The LocusKit schema is registered as `AcceptedFactRegrade` does.
        try await storage.open(schema: LocusKitSchema.schema)
        return try await storage.transaction(isolation: .serializable) { txn in
            let estate = try await FactSourceRegrade.estateIdentity(rows: txn.rowStore)
            let facts = try await txn.rowStore.query(table: "kg_facts", where: nil,
                orderBy: [OrderClause(column: Column(table: "kg_facts", name: "id"), direction: .ascending)],
                limit: nil, offset: nil)
                .filter { FactSourceRegrade.covers(FactSourceRegrade.int64($0["adjectiveBitmap"])) }
            var counts = Counts()
            // Each source's trail is read once per run: a source has many facts.
            var trails: [Data: [AuditEvent]] = [:]
            for fact in facts {
                let sourceID = LocusID.storageText(fact["sourceDrawerID"]) ?? ""
                guard !sourceID.isEmpty, let source = try await LocusID.preferredRow(table: "drawers", id: sourceID, rows: txn.rowStore) else {
                    if try await markStoredFloorWithoutSource(fact: fact, sourceID: sourceID,
                        rows: txn.rowStore, auditLog: txn.auditLog, estateUuid: estate.uuid,
                        stamp: { try EstateClock.estateStamp(estateText: estate.raw, now: now) }) {
                        counts.regraded += 1
                    }
                    continue
                }
                if trails[Data(LocusID.key(sourceID).utf8)] == nil {
                    trails[Data(LocusID.key(sourceID).utf8)] = try await txn.auditLog.eventsForRow(
                        RowKeyDerivation.deterministicRowKey(from: sourceID))
                }
                let derived = try await reDerivedFloor(fact: fact, source: source, trail: trails[Data(LocusID.key(sourceID).utf8)] ?? [],
                                                       auditLog: txn.auditLog)
                let note = derived.fellBack ? FactSourceRegrade.floorReadTodayNote
                    : derived.cleared.isEmpty ? "" : FactSourceRegrade.trailClearedNote(derived.cleared)
                let outcome = try await FactSourceRegrade.writeLax(fact: fact, source: source, sourceID: sourceID,
                    floorOverride: derived.floor, note: note, rows: txn.rowStore, auditLog: txn.auditLog, estateUuid: estate.uuid,
                    actor: actor, stamp: { try EstateClock.estateStamp(estateText: estate.raw, now: now) })
                if outcome == .regraded {
                    counts.regraded += 1
                    if derived.fellBack { counts.fellBack += 1 }
                    if !derived.cleared.isEmpty {
                        counts.trailCleared += 1
                        counts.trailClearedFields += derived.cleared.count
                    }
                }
            }
            return counts
        }
    }

}
