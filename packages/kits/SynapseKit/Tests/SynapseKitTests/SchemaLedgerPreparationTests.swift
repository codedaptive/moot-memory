// SchemaLedgerPreparationTests.swift
//
// `VectorStore.prepareSchemaLedger(storage:)` and
// `VectorRepresentationClaims.prepareSchemaLedger(storage:)` move the
// vector tier's schema-version ledger rows from their former kit ids
// (VectorKit / VectorKitClaims) to the current ids before the ladder runs.
//
// Tests:
//   1. The constants: the current id is the declared kit id and the former
//      ids are the pinned rename pair.
//   2. Fresh storage: no row under either id, prepare is a no-op and creates
//      nothing.
//   3. Legacy row: a `VectorKit` v6 row moves to `SynapseKit` at v6 and the
//      old id has no row; the claims ledger does the same for v1.
//   4. Rows under both ids (the generation-3 SQLite fixture of §5 plus a
//      `SynapseKit` row at the current declaration version): prepare does
//      not throw, both rows stay with their
//      versions, and prepare + migrate keeps the row at generation 3. The
//      claims ledger likewise passes with both its rows left in place.
//   5. SQLite estate a pre-rename runtime left behind (ledger row `VectorKit`
//      at the current declaration version, one `vectors` row at generation
//      3): prepare + migrate keeps the
//      row at generation 3 and the ledger carries one row, under `SynapseKit`.
//      Control: migrate without prepare replays the ladder and folds the
//      generation to 0 (the failure the preparation exists to prevent).
//
// This file declares the suite and tests 1 to 4. Test 5: +SQLiteEstate. Helpers: +Fixtures.

import Foundation
import PersistenceKit
import PersistenceKitInMemory
import PersistenceKitSQLite
import Testing
@testable import SynapseKit

@Suite("SchemaLedgerPreparation", .scratchDirectory)
struct SchemaLedgerPreparationTests {
    // MARK: §1 Constants

    @Test
    func constantsPinTheRenamePair() {
        #expect(VectorStore.kitID == "SynapseKit")
        #expect(VectorStore.schemaDeclaration.kitID == VectorStore.kitID)
        #expect(VectorStore.formerKitIDs == ["VectorKit"])
        #expect(VectorRepresentationClaims.kitID == "SynapseKitClaims")
        #expect(VectorRepresentationClaims.schemaDeclaration.kitID == VectorRepresentationClaims.kitID)
        #expect(VectorRepresentationClaims.formerKitIDs == ["VectorKitClaims"])
    }

    // MARK: §2 Fresh storage

    @Test
    func freshStorageIsANoOp() async throws {
        let storage = inMemory()
        try await VectorStore.prepareSchemaLedger(storage: storage)
        try await VectorRepresentationClaims.prepareSchemaLedger(storage: storage)
        #expect(try await version(storage, VectorStore.kitID) == 0)
        #expect(try await version(storage, "VectorKit") == 0)
        #expect(try await version(storage, VectorRepresentationClaims.kitID) == 0)
        #expect(try await version(storage, "VectorKitClaims") == 0)
    }

    // MARK: §3 Legacy rows move

    @Test
    func legacyRowsMoveToTheCurrentIds() async throws {
        let storage = inMemory()
        try await seedLedger(storage, kitID: "VectorKit", version: 6)
        try await seedLedger(storage, kitID: "VectorKitClaims", version: 1)

        try await VectorStore.prepareSchemaLedger(storage: storage)
        try await VectorRepresentationClaims.prepareSchemaLedger(storage: storage)

        #expect(try await version(storage, VectorStore.kitID) == 6)
        #expect(try await version(storage, "VectorKit") == 0)
        #expect(try await version(storage, VectorRepresentationClaims.kitID) == 1)
        #expect(try await version(storage, "VectorKitClaims") == 0)

        // A second call finds nothing to move and changes nothing.
        try await VectorStore.prepareSchemaLedger(storage: storage)
        #expect(try await version(storage, VectorStore.kitID) == 6)
    }

    // MARK: §4 Conflict warns and leaves both rows

    @Test
    func rowsUnderBothIdsWarnAndAreLeftInPlace() async throws {
        // Pinned fixture (shared with the CorpusKit pair):
        // `VectorKit` at the current declaration version with one `vectors` row at
        // generation 3, plus a `SynapseKit` ledger row at the same version. Prepare
        // returns normally, both ledger
        // rows keep their versions, and migrate under the current id finds
        // its ladder position there — the row stays at generation 3.
        let conflicted = try await sqliteVectorStateAfterMigrate(
            prepareFirst: true, seedCurrentIDRow: true)
        #expect(conflicted.rows == 1)
        #expect(conflicted.generation == 3)
        #expect(conflicted.newVersion == VectorStore.schemaDeclaration.version)
        #expect(conflicted.oldVersion == VectorStore.schemaDeclaration.version)

        // The claims ledger applies the same policy.
        let storage = inMemory()
        try await seedLedger(storage, kitID: "VectorKitClaims", version: 1)
        try await seedLedger(storage, kitID: VectorRepresentationClaims.kitID, version: 1)
        try await VectorRepresentationClaims.prepareSchemaLedger(storage: storage)
        #expect(try await version(storage, "VectorKitClaims") == 1)
        #expect(try await version(storage, VectorRepresentationClaims.kitID) == 1)
    }
}
