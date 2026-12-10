// SchemaLedgerPreparationTests+SQLiteEstate.swift
//
// SchemaLedgerPreparationTests test 5: a pre-rename SQLite estate keeps its generation when prepared,
// and folds it to zero when not. The suite: SchemaLedgerPreparationTests.swift; its helpers:
// SchemaLedgerPreparationTests+Fixtures.swift.

import Foundation
import PersistenceKit
import PersistenceKitInMemory
import PersistenceKitSQLite
import Testing
@testable import SynapseKit

extension SchemaLedgerPreparationTests {
    // MARK: §5 SQLite: the ladder does not replay after preparation

    @Test
    func preparedSQLiteEstateKeepsItsGeneration() async throws {
        let prepared = try await sqliteVectorStateAfterMigrate(prepareFirst: true)
        #expect(prepared.rows == 1)
        #expect(prepared.generation == 3)
        #expect(prepared.newVersion == VectorStore.schemaDeclaration.version)
        #expect(prepared.oldVersion == 0)
    }

    @Test
    func unpreparedSQLiteEstateReplaysAndFoldsGenerationToZero() async throws {
        // Control: the failure the preparation exists to prevent, observed.
        let replayed = try await sqliteVectorStateAfterMigrate(prepareFirst: false)
        #expect(replayed.rows == 1)
        #expect(replayed.generation == 0)
        #expect(replayed.newVersion == VectorStore.schemaDeclaration.version)
        #expect(replayed.oldVersion == VectorStore.schemaDeclaration.version)
    }
}
