import Foundation
import MootProductIdentity
import OSLog
import PersistenceKit
import SubstrateKernel
import SubstrateLib
import SubstrateTypes

/// The repair's log: counts only, never a row id or content (drawer rows it
/// repaired but could not decode, rows it wrote into a forbidden combination,
/// and accepted drawers and facts outside the trust floor). Category per module
/// convention.
private let accessFieldRepairLog = Logger(subsystem: MootProductIdentity.Logging.subsystem,
                                          category: "LocusKit.AccessFieldRepair")

extension AccessFieldRepair {
    /// Maps every row of `storage`'s drawers, kg_facts and tunnels whose
    /// `adjectiveBitmap` holds an undeclared value, or is secret and public
    /// together (`declared`), in one transaction, and returns the run's
    /// `Counts`: how many rows of each table it wrote, how many of those are not
    /// `fileable`, and the S-41 observation counts described below. One audit
    /// event per written row: verb `verb`, actor
    /// `actor`, the row's before and after bitmaps, and a reason that names the
    /// table and the cause and no content (`reason`). A repaired drawer's
    /// `content_fingerprint` is refreshed in the same update; a drawer row that
    /// does not decode keeps its stored fingerprint and is still repaired, and
    /// the count of such rows is logged. A written row that is not `fileable`
    /// (its new bitmap fails a forbidden combination, checked by
    /// `ForbiddenCombinations.check` with the state read from the written
    /// bitmap, or its state raw is undeclared) is written anyway and counted
    /// (`Counts.forbiddenCombinations`; LOCUSKIT_SPEC § FACT_SOURCE_REGRADE,
    /// Upgrade), and the count is
    /// logged. S-41 also counts declared accepted drawers and facts whose
    /// post-repair trust (adjective bits 18-23) is outside 3...5, including rows
    /// left unchanged, on every run; tunnels are not counted. These observations
    /// add no writes, are excluded from `Counts.total`, and add no upgrade step.
    /// Each nonzero count is logged through OSLog, `LocusKit.AccessFieldRepair`,
    /// with no id or content. The access event is built directly: a stored row
    /// in any state, including Cluster B/C, may hold such a
    /// value, while `mutate` is a self-loop only on the four Cluster-A states
    /// (active, pending, contested and accepted). Events are stamped at `now`
    /// from the estate's clock (`EstateClock.estateStamp`), the one its
    /// `DrawerStore` and the re-grade repairs run after it stamp from, so no
    /// two of their stamps tie.
    public static func backfill(storage: any Storage, now: Date) async throws -> Counts {
        // The LocusKit schema is registered as `AcceptedFactRegrade` does.
        try await storage.open(schema: LocusKitSchema.schema)
        return try await storage.transaction(isolation: .serializable) { txn in
            let estate = try await FactSourceRegrade.estateIdentity(rows: txn.rowStore)
            // Built once: generating the families is the costly part of a
            // fingerprint.
            let families = EstateFingerprintFamilies(estateUUID: estate.uuid.uuidString)
            var counts = Counts()
            var undecodable = 0
            for table in tables {
                let rows = try await txn.rowStore.query(table: table.name, where: nil,
                    orderBy: [OrderClause(column: Column(table: table.name, name: "id"), direction: .ascending)],
                    limit: nil, offset: nil)
                var written = 0
                for row in rows {
                    let prior = FactSourceRegrade.int64(row["adjectiveBitmap"])
                    let after = declared(prior)
                    // S-41 observes the post-repair bitmap before skipping an
                    // unchanged row, so reruns report the same accepted rows.
                    if FactSourceRegrade.declaredState(after) == .accepted,
                       !(3...5).contains(BitField.extractField(after, shift: 18, width: 6)) {
                        switch table.name {
                        case "drawers": counts.acceptedOutsideFloorDrawers += 1
                        case "kg_facts": counts.acceptedOutsideFloorFacts += 1
                        default: break
                        }
                    }
                    let id = FactSourceRegrade.string(row["id"])
                    guard after != prior else { continue }
                    let operational = FactSourceRegrade.int64(row["operationalBitmap"])
                    let provenance = FactSourceRegrade.int64(row[table.provenance])
                    if !fileable(after, operational: operational, provenance: provenance) {
                        counts.forbiddenCombinations += 1
                    }
                    // Drawers carry their own lattice anchor; facts and tunnels
                    // have none of their own, so theirs is empty.
                    let anchor = SubstrateTypes.LatticeAnchor.udcQid(
                        FactSourceRegrade.string(row["udcCode"]), qid: FactSourceRegrade.string(row["wikidataQID"]))
                    var values: [String: TypedValue] = ["adjectiveBitmap": .bitmap(after)]
                    if table.name == "drawers" {
                        // The drawer fingerprint hashes the adjective bitmap,
                        // and readers take the stored column as the row's
                        // fingerprint, so it is refreshed in the same update,
                        // as every drawer write refreshes it
                        // (`DrawerStore.refreshContentFingerprint`).
                        // A row that does not decode (a stored value the
                        // decoder refuses, such as a non-UUID lineage) has no
                        // fingerprint a reader could trust anyway: its access
                        // is still tightened and its stored fingerprint left as
                        // it is, so one bad row never rolls back the repair of
                        // every other row.
                        var repaired = row.values
                        repaired["adjectiveBitmap"] = .bitmap(after)
                        if let drawer = try? DrawerStore.drawerFromRow(StorageRow(values: repaired)) {
                            let fingerprint = families.fingerprint(of: drawer)
                            values["content_fingerprint"] = .blob(Data(fingerprint.toBytes()))
                        } else {
                            undecodable += 1
                        }
                    }
                    _ = try await txn.rowStore.update(table: table.name, values: values,
                        where: .eq(Column(table: table.name, name: "id"), .text(id))) // id-binding: stored-row key; row read by repair
                    try await txn.auditLog.append(AuditEvent(estateUuid: estate.uuid,
                        rowId: RowKeyDerivation.deterministicRowKey(from: id),
                        hlc: EstateClock.estateStamp(estateText: estate.raw, now: now), verb: verb,
                        beforeBitmaps: (prior, operational, provenance), afterBitmaps: (after, operational, provenance),
                        beforeLatticeAnchor: anchor, afterLatticeAnchor: anchor, actor: actor,
                        reason: reason(prior: prior, table: table.name)))
                    written += 1
                }
                switch table.name {
                case "drawers": counts.drawers = written
                case "kg_facts": counts.kgFacts = written
                default: counts.tunnels = written
                }
            }
            if undecodable > 0 {
                // A count only: the rows' ids and content are not logged.
                accessFieldRepairLog.warning(
                    "access-field repair: \(undecodable, privacy: .public) drawer row(s) did not decode; their stored fingerprint was kept")
            }
            if counts.forbiddenCombinations > 0 {
                // A count only: the rows' ids and content are not logged.
                accessFieldRepairLog.warning(
                    "access-field repair: \(counts.forbiddenCombinations, privacy: .public) repaired row(s) now fail a forbidden combination or carry an undeclared state")
            }
            if counts.acceptedOutsideFloorDrawers > 0 {
                accessFieldRepairLog.warning(
                    "access-field repair: \(counts.acceptedOutsideFloorDrawers, privacy: .public) accepted drawer(s) have trust outside 3...5")
            }
            if counts.acceptedOutsideFloorFacts > 0 {
                accessFieldRepairLog.warning(
                    "access-field repair: \(counts.acceptedOutsideFloorFacts, privacy: .public) accepted fact(s) have trust outside 3...5")
            }
            return counts
        }
    }
}
