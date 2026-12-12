import Foundation
import PersistenceKit

extension KGFactIdentityBackfill {
    /// Run the backfill against `storage`.
    ///
    /// Opening the store applies the LocusKit schema ladder first — the
    /// v12 → v13 migration adds the three identity columns to estates
    /// that predate them, which is why this routes through the
    /// substrate open path and never raw SQLite.
    ///
    /// - Parameters:
    ///   - storage: The estate's storage backend, already keyed.
    ///   - resolveForeignKey: Maps a candidate stable source key to the
    ///     lineage id a palace import would have minted for it. The
    ///     caller injects `DrawerMapping.lineageID(forStableSourceKey:)`
    ///     from VaultKit — injected because LocusKit sits below VaultKit
    ///     and must not import it.
    ///   - now: The instant the store's open runs at (stamps a fresh
    ///     estate's manifest `created_at` / `last_modified`). The caller
    ///     supplies it.
    /// - Returns: Per-class counts for the upgrade transcript.
    public static func run(
        storage: any Storage,
        resolveForeignKey: @Sendable (String) -> UUID,
        now: Date
    ) async throws -> KGFactIdentityBackfillReport {
        // DrawerStore's init runs `storage.open(schema:)`, which applies the
        // v12 → v13 addColumn migration to an estate that predates the identity
        // columns, before any row below is read or written.
        let store = try await DrawerStore(storage: storage, now: now)

        // Evidence 1 — the drawers table, ALL lifecycle states. A
        // withdrawn drawer's id is still a genuine local drawer id; no
        // state predicate belongs here. Only the four columns the rules
        // need are used.
        let drawerRows = try await storage.rowStore.query(table: "drawers")
        var drawerBitmaps: [Data: [StorageRow]] = [:]
        var lineageSet: Set<UUID> = []
        for row in drawerRows {
            let id = textValue(row["id"])
            if !id.isEmpty {
                drawerBitmaps[Data(LocusID.key(id).utf8), default: []].append(row)
            }
            if let lineage = UUID(uuidString: textValue(row["lineageID"])) {
                lineageSet.insert(lineage)
            }
        }

        // Evidence 2 — every fact, retired included: a retired fact's
        // misfiled identity is still a misfiled identity.
        let facts = try await store.allKGFactsIncludingRetired()

        // Evidence 3 — triple ids. The importer files temporal-validity
        // siblings with `subject = <triple id>` and `predicate =
        // "temporal:…"`; nothing else ever writes a `temporal:` subject.
        // A value appearing there is an imported triple's own id.
        let temporalSubjects = Set(
            facts.lazy
                .filter { $0.predicate.hasPrefix("temporal:") }
                .map(\.subject)
        )

        var report = KGFactIdentityBackfillReport()
        for fact in facts {
            let value = fact.sourceDrawerID
            guard !value.isEmpty else { continue }
            report.scanned += 1

            // Evaluate ALL FOUR rules; act only on exactly one match.
            let localRow = LocusID.preferredRow(drawerBitmaps[Data(LocusID.key(value).utf8)] ?? [], id: value)
            let isLocalDrawer = localRow != nil
            let isHostIdentity = knownHostIdentities.contains(value)
            let isForeignKey = lineageSet.contains(resolveForeignKey(value))
            let isTripleID = temporalSubjects.contains(value)
            let matches = [isLocalDrawer, isHostIdentity, isForeignKey, isTripleID]
                .filter { $0 }.count
            guard matches == 1 else {
                report.unclassified += 1
                continue
            }

            if let localRow {
                // Class A: correct where it is. The sensitivity inheritance
                // applies ONLY to the all-zero verb-default shape (both bitmaps
                // zero); nonzero bitmaps carry real state (retired, elevated,
                // …) and are never clobbered.
                report.localDrawerIDs += 1
                let source = (adjective: storedBitmapValue(localRow["adjectiveBitmap"]),
                              provenance: storedBitmapValue(localRow["provenance"]))
                if fact.adjectiveBitmap == 0, fact.provenanceBitmap == 0,
                   source.adjective != 0 || source.provenance != 0 {
                    _ = try await storage.rowStore.update(
                        table: "kg_facts",
                        values: [
                            "adjectiveBitmap": .bitmap(source.adjective),
                            "provenanceBitmap": .bitmap(source.provenance),
                        ],
                        where: .eq(Column(table: "kg_facts", name: "id"), .text(fact.id)))
                    report.inheritanceApplied += 1
                }
                continue
            }

            // Classes B/C/D move the value. The target must be empty:
            // no writer ever produced a row with both `sourceDrawerID`
            // and an identity column populated, so an occupied target
            // means evidence this rule set does not cover — leave it.
            let targetColumn: String
            if isHostIdentity {
                guard fact.addedBy.isEmpty else { report.unclassified += 1; continue }
                targetColumn = "addedBy"
                report.hostIdentities += 1
            } else if isForeignKey {
                guard fact.foreignSourceKey.isEmpty else { report.unclassified += 1; continue }
                targetColumn = "foreignSourceKey"
                report.foreignPalaceKeys += 1
            } else {
                guard fact.foreignRecordID.isEmpty else { report.unclassified += 1; continue }
                targetColumn = "foreignRecordID"
                report.tripleIDs += 1
            }
            // One UPDATE per row: target set and `sourceDrawerID`
            // cleared together, so the row is never in a half-moved
            // state and a re-run never sees it again.
            _ = try await storage.rowStore.update(
                table: "kg_facts",
                values: [
                    targetColumn: .text(value),
                    "sourceDrawerID": .text(""),
                ],
                where: .eq(Column(table: "kg_facts", name: "id"), .text(fact.id)))
        }
        return report
    }

    // MARK: - Row value coercion

    /// TEXT read-back tolerant of `.text`/`.uuid` (SQLite stores UUIDs
    /// as TEXT; InMemory round-trips the typed value).
    private static func textValue(_ v: TypedValue?) -> String {
        switch v {
        case .text(let s): return s
        case .uuid(let u): return u.uuidString
        default: return ""
        }
    }
}
