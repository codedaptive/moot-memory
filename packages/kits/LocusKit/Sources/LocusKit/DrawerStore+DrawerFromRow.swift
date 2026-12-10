// DrawerStore+DrawerFromRow.swift
//
// `drawerFromRow`: decode one drawer row.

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
    /// Decode a single storage row into a Drawer. Internal so the upgrade's
    /// `AccessFieldRepair` (a repaired drawer) and `DrawerFingerprintRefresh`
    /// (every stale drawer) refresh `content_fingerprint` from the same decode.
    static func drawerFromRow(
        _ row: StorageRow
    ) throws -> Drawer {
        // lineageID — empty-string is the intentional "unset" sentinel and
        // becomes the drawer's own row key (`RowKeyDerivation`: the id itself
        // when it is a UUID, else a SHA-256-derived UUID), so unset rows never
        // collapse onto one lineage and every read of a row decodes the same
        // lineage: the content fingerprint hashes it, so a per-read value
        // would change the fingerprint on every recompute. A row with neither
        // an id nor a lineage has nothing to derive one from and is corrupt.
        // A non-empty string that is not a valid UUID is unambiguous
        // corruption: throwing surfaces it rather than manufacturing a
        // lineage that never existed (which would mislead federation routing
        // and Bradley-Terry reward matching). PersistenceKit raises the same
        // `corruptStoredValue` for a UUID or timestamp parse failure.
        let rawLineage = string(row["lineageID"])
        let lineageID: UUID
        if rawLineage.isEmpty {
            let id = string(row["id"])
            guard !id.isEmpty else {
                throw LocusKitError.corruptStoredValue(table: "drawers", column: "id", storedText: "")
            }
            lineageID = RowKeyDerivation.deterministicRowKey(from: id)
        } else if let parsed = RowKeyDerivation.uuid(fromText: rawLineage) {
            // Only UUID text (36 bytes, hyphenated; LOCUSKIT_SPEC B-7c) is a
            // lineage; a NUL-tailed UUID is corrupt in both ports.
            lineageID = parsed
        } else {
            throw LocusKitError.corruptStoredValue(
                table: "drawers",
                column: "lineageID",
                storedText: rawLineage
            )
        }
        let filedAt = try date(table: "drawers", column: "filedAt", row["filedAt"])
        let parentNodeId = string(row["parent_node_id"])
        return Drawer(
            id: string(row["id"]),
            content: string(row["content"]),
            parentNodeId: parentNodeId,
            sourceFile: optString(row["sourceFile"]),
            chunkIndex: optInt(row["chunkIndex"]),
            addedBy: string(row["addedBy"]),
            filedAt: filedAt,
            // NOT NULL since schema v23: a row without an event time is a
            // corrupt row, never one the reader repairs.
            eventTime: try date(table: "drawers", column: "eventTime", row["eventTime"]),
            embeddingModelID: string(row["embeddingModelID"]),
            tombstonedAt: optDate(row["tombstonedAt"]),
            removedByBatch: optString(row["removedByBatch"]),
            provenance: int64(row["provenance"]),
            adjectiveBitmap: int64(row["adjectiveBitmap"]),
            operationalBitmap: int64(row["operationalBitmap"]),
            lineageID: lineageID,
            udcCode: string(row["udcCode"]),
            udcFacets: optString(row["udcFacets"]),
            wikidataQID: optString(row["wikidataQID"]),
            wikidataQidsSecondary: optString(row["wikidataQidsSecondary"]),
            // SSC facts: NULL on any row the enrichment stage has not
            // written yet (or since the last content write); decodes to nil.
            sscFacts: optString(row["ssc_facts"]),
            // Subject trio. NULL on any row not yet subjected;
            // decodes to nil — the backfill-eligibility signal.
            subject: optString(row["subject"]),
            subjectPipelineVersion: optString(row["subject_pipeline_version"]),
            subjectAt: optDate(row["subject_at"])
        )
    }
}
