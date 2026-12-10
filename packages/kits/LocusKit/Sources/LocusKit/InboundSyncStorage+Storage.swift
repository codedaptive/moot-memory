// InboundSyncStorage+Storage.swift
//
// The `Storage` surfaces of the inbound seam: the row store and each
// transaction's row store apply the inbound rules; the other handles
// forward to `base` unchanged.

import Foundation
import MootProductIdentity
import OSLog
import PersistenceKit
import SubstrateTypes

extension InboundSyncStorage {

    public var configuration: EstateConfiguration { base.configuration }

    /// The row store whose `insertSync` / `upsertSync` apply the inbound
    /// rules. A direct write that carries a re-grade opens its own
    /// transaction on `base`, so the drawer write and the re-grade commit or
    /// roll back together whatever the engine's conflict policy.
    public var rowStore: any RowStore {
        InboundRowStore(base: base.rowStore, auditLog: base.auditLog, scope: .direct(owner: base))
    }

    public var blobStore: any BlobStore { base.blobStore }
    public var auditLog: any AuditLog { base.auditLog }
    public var observer: any StorageObserver { base.observer }

    public var datasetStore: any DatasetStore {
        get throws { try base.datasetStore }
    }

    /// The block's row store applies the inbound rules over the transaction's
    /// own row store (PERSISTENCEKIT_SPEC B-2a), so an inbound sync write made
    /// inside a block is written, and re-grades, on the transaction's
    /// connection. Blob and audit handles are the transaction's own.
    ///
    /// Whether the base holds `erasure_ledger` is asked here, before the
    /// transaction opens (rule 6e): `StorageTransaction` has no
    /// `tableExists`, and the storage's own probe, made inside the block,
    /// would take a second PostgreSQL pool connection (a pool of one waits
    /// for itself) and read outside the transaction's snapshot. The answer,
    /// or the probe's error, is carried into the block's row store, which
    /// reads it only for a drawers sync write or delete: a probe error
    /// refuses that write with nothing written and leaves every other call
    /// in the block untouched.
    public func transaction<T: Sendable>(
        isolation: IsolationLevel,
        _ block: @Sendable (any StorageTransaction) async throws -> T
    ) async throws -> T {
        let ledgerPresence: Result<Bool, any Error>
        do {
            ledgerPresence = .success(try await base.tableExists(ErasureLedgerTables.ledger))
        } catch {
            ledgerPresence = .failure(error)
        }
        return try await base.transaction(isolation: isolation) { txn in
            try await block(InboundTransaction(
                rowStore: InboundRowStore(base: txn.rowStore, auditLog: txn.auditLog,
                                          scope: .transaction(ledgerPresence: ledgerPresence)),
                blobStore: txn.blobStore,
                auditLog: txn.auditLog))
        }
    }
}
