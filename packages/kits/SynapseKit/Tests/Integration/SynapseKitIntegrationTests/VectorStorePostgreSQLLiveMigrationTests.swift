// VectorStorePostgreSQLLiveMigrationTests.swift
//
// The VectorStore v5 -> v6 -> v7 ladder on a live PostgreSQL server. SQLite
// recreates `vectors` to widen its UNIQUE constraint; PostgreSQL alters the
// table in place through the v5 -> v6 hop's `.custom(postgresql:)` statements:
// add `generation`, drop the v5 constraint, install
// UNIQUE(item_id, vector_index, model_id, generation).
//
// Where it lives: the integration group (SynapseKitIntegrationTests, under
// Tests/Integration/), since each case needs a real server. The pin of the hop's
// PostgreSQL text, which needs none, stays in the unit target
// (Tests/SynapseKitTests/VectorStorePostgreSQLMigrationTests.swift).
//
// Gating: the cases run only when POSTGRES_TEST_URL names a server (the root
// Makefile exports it after `make pg-up`). With it unset or empty, the
// `.freshPostgreSQLDatabase` trait settles each case before its body runs: it
// fails when POSTGRES_TEST_REQUIRED is exactly "1", and is a recorded skip
// otherwise; a case never passes without having run. Inside the trait
// `PostgreSQLTestDatabase.url` is never nil, so each case takes it with
// `#require`. Each runs in a throwaway database of its own: one PostgreSQL
// database is one estate, so a v5 fixture needs a database no other test has
// opened.
//
// The v5 fixture is opened through the v5 declaration (the vectors and
// hnsw_graph tables, indices and ladder as schema v5 shipped them), so the
// PostgreSQL DDL, constraint name included, is exactly what a v5 estate holds.
// That declaration, the expected catalog and the storage and catalog helpers:
// VectorStorePostgreSQLLiveMigrationTests+Fixtures.swift.

import Foundation
import Testing
import PersistenceKit
import PersistenceKitPostgreSQL
import PersistenceKitPostgreSQLTestSupport
@testable import SynapseKit

@Suite("VectorStore v5 → v7 migration on live PostgreSQL", .serialized)
struct VectorStorePostgreSQLLiveMigrationTests {

    @Test(.freshPostgreSQLDatabase) func liveV5EstateMigratesToTheDeclaredSchema() async throws {
        let url = try #require(PostgreSQLTestDatabase.url)
        let itemID = "item-\(UUID().uuidString)"
        let rowID = UUID()

        // A v5 estate holding one vector row.
        try await withStorage(url) { storage in
            try await storage.open(schema: Self.v5Declaration)
            _ = try await storage.rowStore.insert(table: "vectors", values: Self.v5Row(id: rowID, itemID: itemID))
        }

        // Reopen at the declared schema: the ladder runs 5 → 6 → 7.
        try await withStorage(url) { storage in
            try await storage.open(schema: VectorStore.schemaDeclaration)

            // The v5 row survives as a serving-generation (0) row.
            let rows = try await storage.rowStore.query(table: "vectors", where: nil)
            #expect(rows.count == 1)
            #expect(rows.first?["id"] == .uuid(rowID))
            #expect(rows.first?["generation"] == .int(0))

            // The wider constraint admits a shadow row for the same position
            // and refuses a second row at the same generation.
            var shadow = Self.v5Row(id: UUID(), itemID: itemID)
            shadow["generation"] = .int(1)
            _ = try await storage.rowStore.insert(table: "vectors", values: shadow)
            var duplicate = Self.v5Row(id: UUID(), itemID: itemID)
            duplicate["generation"] = .int(1)
            // Exactly DuplicateKey (as the Rust port asserts), not any StorageError.
            do {
                _ = try await storage.rowStore.insert(table: "vectors", values: duplicate)
                Issue.record("a second row at generation 1 was admitted")
            } catch StorageError.duplicateKey {
                // expected
            }
        }
        #expect(try await Self.catalog(url) == Self.expectedCatalog)
    }

    @Test(.freshPostgreSQLDatabase) func liveFreshEstateEndsWithTheSameCatalog() async throws {
        let url = try #require(PostgreSQLTestDatabase.url)
        try await withStorage(url) { storage in
            try await storage.open(schema: VectorStore.schemaDeclaration)
        }
        #expect(try await Self.catalog(url) == Self.expectedCatalog)
    }
}
