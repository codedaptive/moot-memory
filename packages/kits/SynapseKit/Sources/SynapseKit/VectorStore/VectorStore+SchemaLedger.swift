// VectorStore+SchemaLedger.swift
// The schema-version ledger identity and its rename preparation.

import PersistenceKit

extension VectorStore {

    // MARK: - Schema declaration (version 7)

    /// The kit id this store's schema-version ledger row is keyed by. The
    /// single source for `schemaDeclaration.kitID`; `formerKitIDs` lists the
    /// ids that row carried under earlier names of the kit.
    public static let kitID = "SynapseKit"

    /// Kit ids this store's ledger row may have carried before `kitID`, oldest first.
    /// `VectorKit` is the kit's former id. `prepareSchemaLedger(storage:)` moves such
    /// a row to `kitID`, and the
    /// GeniusLocusKit capsule reads its pair from here.
    public static let formerKitIDs: [String] = ["VectorKit"]

    /// Move this store's schema-version ledger row from any id in
    /// `formerKitIDs` to `kitID` before `storage.migrate(to: schemaDeclaration)`.
    ///
    /// SECURITY: an absent ledger row under `kitID` makes `migrate(to:)` treat
    /// a populated estate as version 0 and replay the whole ladder against the
    /// current layout; on SQLite the v5→v6 step rebuilds `vectors` through a copy table
    /// that folds every row's `generation` to 0 (darkening a swapped estate's
    /// recall) and fails outright when a serving and a shadow row share a key.
    /// Calling this first keeps the ladder from running on a populated estate
    /// that only changed its name. Outcomes per former id: `.renamed` moves
    /// the row (version and applied-at kept); `.noRow` is a fresh estate or
    /// one already carrying the current id, nothing changes; `.conflict`
    /// (rows under both ids) leaves both rows in place, logs one warning
    /// naming both ids and versions, and returns normally — the estate stays
    /// openable, and the following `migrate(to:)` reads the ladder position
    /// from the current-id row, so nothing replays. Same policy as the
    /// GeniusLocusKit capsule; the operator resolves the duplicate.
    ///
    /// - Parameter storage: The estate storage the store will open on.
    /// - Throws: `SynapseKitError.storeUnavailable` when the rename call
    ///   itself fails (storage error). A conflicted ledger does not throw.
    public static func prepareSchemaLedger(storage: any Storage) async throws {
        try await SchemaLedgerPreparation.moveFormerRows(
            on: storage, from: formerKitIDs, to: kitID)
    }
}
