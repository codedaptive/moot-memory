// DrawerStore+RecallRatings.swift
//
// `recallRatings`: tournament ratings by drawer id.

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
    /// Tournament ratings for `ids`, keyed by drawer id. Ids with no
    /// `recall_ratings` row are absent from the result. One point read per
    /// id through the shared spellings, preferring its exact stored copy;
    /// order of `ids` is irrelevant.
    /// Empty input reads nothing and does not touch the table.
    ///
    /// A read never writes. When the schema ledger carries no row for the
    /// rating declaration's kit id the table has never been created (neither
    /// the 1.8 → 1.9 capsule nor an upsert has run), so no drawer holds a
    /// rating and the read returns empty without creating the table. The
    /// scorer reads ratings on every matrixAware recall, and a frozen estate
    /// must stay byte-identical on disk across a pure read. When the ledger
    /// does carry it, `init` attached the declaration to this storage
    /// (`attachSideDeclarations`), so the read is of a declared table.
    public func recallRatings(ids: [String]) async throws -> [String: RecallRating] {
        var result: [String: RecallRating] = [:]
        if ids.isEmpty { return result }
        guard try await storage.currentSchemaVersion(for: RecallRating.schema.kitID) > 0 else {
            return result
        }
        for id in ids where result[id] == nil {
            let row = try await LocusID.preferredRow(table: "recall_ratings", column: "drawer_id", id: id,
                rows: storage.rowStore)
            guard let row else { continue }
            result[id] = RecallRating(
                drawerID: Self.string(row["drawer_id"]),
                rating: Self.optDouble(row["rating"]) ?? 0,
                contests: Int(Self.int64(row["contests"])),
                updatedAt: try Self.date(table: "recall_ratings", column: "updated_at", row["updated_at"])
            )
        }
        return result
    }
}
