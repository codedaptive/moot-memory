import Foundation
import MootProductIdentity
import OSLog
import PersistenceKit
import SubstrateTypes

/// The row store of `InboundSyncStorage`: sync-tagged inserts and upserts
/// apply the inbound rules (R-7 among them on drawers), a sync-tagged delete
/// of drawers meets S-3 and ledgers the tombstoned rows it removes (R-7);
/// every other call forwards to `base`.
struct InboundRowStore: RowStore {
    let base: any RowStore
    /// The audit log a re-grade applied here appends to: the transaction's
    /// own inside a block, the storage's otherwise.
    let auditLog: any AuditLog
    /// Where this row store's calls run: directly on the storage, or inside a
    /// caller's transaction block (`InboundScope`).
    let scope: InboundScope

    // MARK: Caller-initiated writes and reads (forwarded unchanged)

    func insert(table: String, values: [String: TypedValue]) async throws -> RowHandle {
        try await base.insert(table: table, values: values)
    }

    @discardableResult
    func upsert(table: String, values: [String: TypedValue],
                conflictColumns: [String]) async throws -> RowHandle {
        try await base.upsert(table: table, values: values, conflictColumns: conflictColumns)
    }

    @discardableResult
    func update(table: String, values: [String: TypedValue],
                where predicate: StoragePredicate) async throws -> Int {
        try await base.update(table: table, values: values, where: predicate)
    }

    @discardableResult
    func delete(table: String, where predicate: StoragePredicate) async throws -> Int {
        try await base.delete(table: table, where: predicate)
    }

    func query(table: String, where predicate: StoragePredicate?,
               orderBy: [OrderClause], limit: Int?, offset: Int?) async throws -> [StorageRow] {
        try await base.query(table: table, where: predicate, orderBy: orderBy, limit: limit, offset: offset)
    }

    func count(table: String, where predicate: StoragePredicate?) async throws -> Int {
        try await base.count(table: table, where: predicate)
    }

    func querySkipCorrupt(table: String, where predicate: StoragePredicate?,
                          orderBy: [OrderClause], limit: Int?, offset: Int?,
                          columns: [String]?) async throws -> (rows: [StorageRow], skipped: Int) {
        try await base.querySkipCorrupt(table: table, where: predicate, orderBy: orderBy,
                                        limit: limit, offset: offset, columns: columns)
    }

    func query(table: String, where predicate: StoragePredicate?,
               orderBy: [OrderClause], limit: Int?, offset: Int?,
               columns: [String]?) async throws -> [StorageRow] {
        try await base.query(table: table, where: predicate, orderBy: orderBy,
                             limit: limit, offset: offset, columns: columns)
    }
}
