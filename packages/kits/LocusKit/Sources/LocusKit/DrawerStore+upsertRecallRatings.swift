// DrawerStore+upsertRecallRatings.swift
//
// `upsertRecallRatings`: Write the end-of-day tournament ratings.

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
    /// Make sure the `recall_ratings` ledger exists before it is written.
    /// Populated estates receive the table from the 1.8 → 1.9 estate-format
    /// capsule; a fresh estate is stamped at the current format without
    /// running that capsule, so the store applies the same declaration on
    /// the first write. `migrate(to:)` is a no-op once the table exists.
    /// Only `upsertRecallRatings` calls this: a read never creates the
    /// table (see `recallRatings(ids:)`).
    private func ensureRecallRatingsTable() async throws {
        try await storage.migrate(to: RecallRating.schema)
    }

    /// Write the end-of-day tournament ratings. One `insert or replace`
    /// per rating keyed on `recall_ratings.drawer_id`; `updated_at` is
    /// stored as ISO8601 TEXT. Empty input writes nothing and does not
    /// touch the table.
    public func upsertRecallRatings(_ ratings: [RecallRating]) async throws {
        if ratings.isEmpty { return }
        try await ensureRecallRatingsTable()
        for rating in ratings {
            _ = try await storage.rowStore.upsert(
                table: "recall_ratings",
                values: [
                    "drawer_id": .text(rating.drawerID),
                    "rating": .float(rating.rating),
                    "contests": .int(Int64(rating.contests)),
                    "updated_at": .timestamp(rating.updatedAt),
                ],
                conflictColumns: ["drawer_id"]
            )
        }
    }
}
