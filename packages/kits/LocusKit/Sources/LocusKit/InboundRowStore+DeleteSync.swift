import Foundation
import MootProductIdentity
import OSLog
import PersistenceKit
import SubstrateTypes

extension InboundRowStore {
    /// Inbound tombstone (a hard delete). A tombstone carries no row content,
    /// so R-7's write refusal does not apply; on `drawers`, inside the one
    /// transaction that deletes (a direct call opens it on `owner`; inside a
    /// block the block's transaction is used), in this order, after the
    /// ledger's presence is known (asked of `owner` before its transaction
    /// opens, or carried into the block; a probe error refuses the delete
    /// with nothing deleted, rule 6e):
    /// 1. S-3 (LOCUSKIT_SPEC § S-3, At the sync seam): every row the predicate matches is read,
    ///    and the delete is refused when any of them was ever accepted
    ///    (`refuseEraseOfEverAccepted`).
    /// 2. R-7 (LOCUSKIT_SPEC § R-7): every matched row
    ///    that is tombstoned (state tombstoned, or `tombstonedAt` set), the
    ///    mark a peer's erase leaves, has its stored id recorded in
    ///    `erasure_ledger` unless the ledger already holds it
    ///    (`ledgerTombstonedDrawers`). A row a peer's erase tombstoned with no
    ///    entry would otherwise leave the delete nothing to refuse a pre-erase
    ///    copy. A stored
    ///    id that is neither text nor uuid throws `typeMismatch` on `id`; an
    ///    estate with no readable `estate_uuid` throws
    ///    `eraseLedgerNoEstateRefusal`. Both are decided before anything is
    ///    written, and a storage with no `erasure_ledger` table records nothing.
    /// 3. The delete. A live (never erased) row is deleted with no ledger
    ///    entry.
    ///
    /// `SensitivityFilteredStorage.deleteSync` runs its ceiling guard first
    /// and forwards here only a delete it admits, so a delete it blocks
    /// ledgers nothing. Every other table forwards unchanged.
    @discardableResult
    func deleteSync(table: String, where predicate: StoragePredicate) async throws -> Int {
        guard table == "drawers" else { return try await base.deleteSync(table: table, where: predicate) }
        switch scope {
        case .direct(let owner):
            let ledgerPresent = try await owner.tableExists(ErasureLedgerTables.ledger)
            return try await owner.transaction(isolation: .serializable) { [self] txn in
                try await Self.refuseEraseOfEverAccepted(matching: predicate, rows: txn.rowStore,
                                                         auditLog: txn.auditLog)
                try await ledgerTombstonedDrawers(matching: predicate, rows: txn.rowStore,
                                                  ledgerPresent: ledgerPresent)
                return try await txn.rowStore.deleteSync(table: table, where: predicate)
            }
        case .transaction(let ledgerPresence):
            let ledgerPresent = try ledgerPresence.get()
            try await Self.refuseEraseOfEverAccepted(matching: predicate, rows: base, auditLog: auditLog)
            try await ledgerTombstonedDrawers(matching: predicate, rows: base, ledgerPresent: ledgerPresent)
            return try await base.deleteSync(table: table, where: predicate)
        }
    }

    /// Record in `erasure_ledger` the stored id of every drawers row
    /// `predicate` matches that is tombstoned (`isTombstoned`), before a
    /// peer's tombstone deletes those rows (rule 2 of `deleteSync`). Every
    /// match is read (no limit), because the engine's predicate names the key
    /// in more than one form. All reads (the ids, the ledger, the estate) come
    /// before the first insert (`pendingErasures`), so a refusal writes
    /// nothing. Runs on `rows`, the delete's transaction; `ledgerPresent` is
    /// the ledger's presence, asked before that transaction opened.
    private func ledgerTombstonedDrawers(matching predicate: StoragePredicate, rows: any RowStore,
                                         ledgerPresent: Bool) async throws {
        let held = try await rows.query(table: "drawers", where: predicate, orderBy: [],
                                        limit: nil, offset: nil)
        let ids = try held.filter(Self.isTombstoned).map { try Self.ledgerID($0["id"]) }
        try await record(try await Self.pendingErasures(ids, rows: rows, ledgerPresent: ledgerPresent),
                         rows: rows)
    }
}
