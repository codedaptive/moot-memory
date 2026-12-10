// DrawerStore+countMissingSubject.swift
//
// `countMissingSubject`: Producer-contract regeneration count for live, non-empty-content drawers.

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
    /// Producer-contract regeneration count for live, non-empty-content drawers.
    /// Counts an absent subject, NULL producer provenance (`subject_pipeline_version`),
    /// or a producer version different from `pipelineVersion`. A NULL version
    /// counts for every requested producer, even when a subject is present.
    /// The explicit NULL-version predicate is needed because inequality with
    /// NULL is unknown, not true, under storage's three-valued logic.
    /// Projects only `id`, so no text column is materialized.
    public func countMissingSubject(pipelineVersion: String) async throws -> Int {
        let rows = try await storage.rowStore.query(
            table: "drawers",
            where: .and([
                .isNull(Column(table: "drawers", name: "tombstonedAt")),
                .neq(Column(table: "drawers", name: "content"), .text("")),
                .or([
                    .isNull(Column(table: "drawers", name: "subject")),
                    .isNull(Column(table: "drawers", name: "subject_pipeline_version")),
                    .neq(Column(table: "drawers", name: "subject_pipeline_version"),
                         .text(pipelineVersion)),
                ]),
            ]),
            orderBy: [], limit: nil, offset: nil, columns: ["id"]
        )
        return rows.count
    }
}
