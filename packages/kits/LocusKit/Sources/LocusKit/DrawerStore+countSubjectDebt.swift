// DrawerStore+countSubjectDebt.swift
//
// `countSubjectDebt`: Presence debt, NULL-only: live rows with non-empty content and NO subject at
// all — the subject-backfill drain lane's `pending` and the strict complement of what any producer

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
    /// Presence debt, NULL-only: live rows with non-empty content
    /// and NO subject at all — the subject-backfill drain lane's
    /// `pending` and the strict complement of what any producer has
    /// settled. Distinct from `countMissingSubject(pipelineVersion:)`,
    /// which adds producer-version mismatches (regeneration debt).
    /// Projected to `id` only.
    public func countSubjectDebt() async throws -> Int {
        try await countSubjectDebt(includingPipelines: [])
    }

    /// Tier-aware debt count: NULL rows plus rows produced under
    /// any of `includingPipelines`. A single `COUNT(*)` query
    /// (`RowStore.count(table:where:)`) answers it without decoding rows, on
    /// the same five-second poll cadence as `countSpanIndexDebt`.
    public func countSubjectDebt(includingPipelines pipelines: [String]) async throws -> Int {
        try await countSubjectDebt(includingPipelines: pipelines, refusedBy: nil)
    }

    /// Debt count for one producer: the tier-aware count minus the rows
    /// that producer has refused (`subjectRefusedMarker(for:)`).
    public func countSubjectDebt(includingPipelines pipelines: [String], refusedBy: String?) async throws -> Int {
        try await storage.rowStore.count(
            table: "drawers",
            where: Self.subjectDebtPredicate(includingPipelines: pipelines, refusedBy: refusedBy))
    }
}
