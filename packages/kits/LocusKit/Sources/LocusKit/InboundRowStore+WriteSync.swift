import Foundation
import MootProductIdentity
import OSLog
import PersistenceKit
import SubstrateTypes

extension InboundRowStore {
    // MARK: Sync-tagged writes: the inbound rules

    /// Inbound sync insert: the row is written with its device-local bits
    /// recomputed (`InboundDeviceLocalBits.apply`) and, for a first-time
    /// kg_facts row, its access filed under the stricter of its own and its
    /// held source's (an accepted row that filing tightens is filed contested,
    /// with its demotion event); a drawer row that re-grades its source
    /// re-derives the source's facts in the same transaction; a drawer row for
    /// a drawer erased here is refused (R-7). Each rule may refuse the row.
    func insertSync(table: String, values: [String: TypedValue]) async throws -> RowHandle {
        try await writeSync(table: table, values) { rows, admitted in
            try await rows.insertSync(table: table, values: admitted)
        }
    }

    /// Inbound sync upsert: the same rules as `insertSync`.
    @discardableResult
    func upsertSync(table: String, values: [String: TypedValue],
                    conflictColumns: [String]) async throws -> RowHandle {
        try await writeSync(table: table, values) { rows, admitted in
            try await rows.upsertSync(table: table, values: admitted, conflictColumns: conflictColumns)
        }
    }

    /// One sync-tagged write: the re-grade plan decided, the device-local bits
    /// and the arrival rule applied, then `write`, then the re-grade and any
    /// arrival demotion, all in one transaction when there is either (the
    /// caller's block, or one `owner` opens). Every drawers row takes that
    /// transaction, with the ledger's presence known before it opens (asked
    /// of `owner`, or carried into the block; a probe error refuses the row
    /// with nothing written, rule 6e): R-7 is checked inside it first (`refuseWriteToErasedDrawer`,
    /// LOCUSKIT_SPEC § R-7), so a drawer this device erased is never written
    /// again from a peer, and its reads and the write commit together. A drawer
    /// row with an erase marker (`expungedDrawer`) is a peer's erase: S-3 is
    /// then checked before the write (`refuseEraseOfEverAccepted`,
    /// LOCUSKIT_SPEC § S-3), and its id is recorded in `erasure_ledger` in the same
    /// transaction, so the erase outlives a peer's later tombstone of the row
    /// (LOCUSKIT_SPEC § R-7). That holds when the drawer has no row here too:
    /// the erase wins, and is ledgered. The entry is decided
    /// (`pendingErasures`) and inserted (`record`) before the row is written,
    /// so its refusals write nothing, and a failed write leaves at most an
    /// entry for a drawer whose erase was sent, fail closed, never an applied
    /// erase without its entry: an id that is neither text nor uuid throws
    /// `typeMismatch` on `id` (`ledgerID`, before the transaction), and an
    /// estate with no readable `estate_uuid` throws
    /// `eraseLedgerNoEstateRefusal`. Rows of every other table with no
    /// re-grade or demotion are written directly.
    private func writeSync(table: String, _ values: [String: TypedValue],
                           write: @Sendable (any RowStore, [String: TypedValue]) async throws -> RowHandle)
        async throws -> RowHandle {
        let plan = try await regradePlan(table: table, values)
        let filing = try await FactSourceRegrade.normalizedArrival(table: table,
            InboundDeviceLocalBits.apply(table: table, values, rows: base), rows: base)
        let admitted = filing.values
        let erased = Self.expungedDrawer(table: table, values)
        // The ledger key of an erase marker, derived (and an id the ledger
        // cannot hold refused) before anything is written.
        let erasedID = try erased.map { _ in try Self.ledgerID(values["id"]) }
        let drawer = table == "drawers"
        guard plan != nil || filing.demotion != nil || drawer else { return try await write(base, admitted) }
        switch scope {
        case .direct(let owner):
            // Only a drawers row reads the ledger (R-7, and an erase
            // marker's entry); its presence is asked before the
            // transaction opens (rule 6e).
            let ledgerPresent = try await drawer ? owner.tableExists(ErasureLedgerTables.ledger) : false
            return try await owner.transaction(isolation: .serializable) { [self] txn in
                if drawer {
                    try await Self.refuseWriteToErasedDrawer(values, rows: txn.rowStore,
                                                             ledgerPresent: ledgerPresent)
                }
                if let erased {
                    try await Self.refuseEraseOfEverAccepted(matching: erased, rows: txn.rowStore,
                                                             auditLog: txn.auditLog)
                }
                let pending = try await Self.pendingErasures(erasedID.map { [$0] } ?? [], rows: txn.rowStore,
                                                             ledgerPresent: ledgerPresent)
                try await record(pending, rows: txn.rowStore)
                let handle = try await write(txn.rowStore, admitted)
                try await follow(plan, filing.demotion, rows: txn.rowStore, auditLog: txn.auditLog)
                return handle
            }
        case .transaction(let ledgerPresence):
            let ledgerPresent = try drawer ? ledgerPresence.get() : false
            if drawer { try await Self.refuseWriteToErasedDrawer(values, rows: base, ledgerPresent: ledgerPresent) }
            if let erased {
                try await Self.refuseEraseOfEverAccepted(matching: erased, rows: base, auditLog: auditLog)
            }
            let pending = try await Self.pendingErasures(erasedID.map { [$0] } ?? [], rows: base,
                                                         ledgerPresent: ledgerPresent)
            try await record(pending, rows: base)
            let handle = try await write(base, admitted)
            try await follow(plan, filing.demotion, rows: base, auditLog: auditLog)
            return handle
        }
    }
}
