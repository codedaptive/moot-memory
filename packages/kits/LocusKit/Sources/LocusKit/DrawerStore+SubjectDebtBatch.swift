// DrawerStore+SubjectDebtBatch.swift
//
// Subject debt batches.

import Foundation
import CryptoKit
import MootProductIdentity
import OSLog
import IntellectusLib
import SubstrateKernel
import SubstrateLib
import SubstrateTypes
import PersistenceKit

extension DrawerStore {
    /// The subject-backfill sweep enumerator: up to `limit`
    /// subject-debt rows in deterministic eventTime-then-id order, fully
    /// hydrated so the producer can read `content`. Settled-work skip is
    /// structural — a row whose subject was written no longer matches
    /// the predicate, so reruns never revisit it.
    public func subjectDebtBatch(limit: Int) async throws -> [Drawer] {
        try await subjectDebtBatch(limit: limit, includingPipelines: [])
    }

    /// Tier-aware sweep enumerator. NULL rows plus rows produced
    /// under any of `includingPipelines` — a written minillm-v1 subject
    /// leaves the predicate (the producer's own tier is never in its
    /// list), so settled-skip still holds.
    public func subjectDebtBatch(
        limit: Int, includingPipelines pipelines: [String]
    ) async throws -> [Drawer] {
        try await subjectDebtBatch(limit: limit, includingPipelines: pipelines, refusedBy: nil)
    }

    /// Sweep enumerator for one producer: the tier-aware batch minus the
    /// rows that producer has refused.
    public func subjectDebtBatch(
        limit: Int, includingPipelines pipelines: [String], refusedBy: String?
    ) async throws -> [Drawer] {
        let rows = try await storage.rowStore.query(
            table: "drawers",
            where: Self.subjectDebtPredicate(includingPipelines: pipelines, refusedBy: refusedBy),
            orderBy: [
                OrderClause(column: Column(table: "drawers", name: "eventTime"), direction: .ascending),
                OrderClause(column: Column(table: "drawers", name: "id"), direction: .ascending),
            ],
            limit: limit, offset: nil, columns: nil
        )
        return try Self.decodeDrawerRowsSkipCorrupt(rows, scan: "subjectDebtBatch")
    }
}
