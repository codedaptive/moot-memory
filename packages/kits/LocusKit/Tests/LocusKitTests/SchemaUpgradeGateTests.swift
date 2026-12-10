// SchemaUpgradeGateTests.swift
//
// The value-only schema upgrade checks: the schema-24 hop declaration and the upgradePath gate.
// The file-backed ladder is SchemaUpgradeTests.

import Testing
import Foundation
import PersistenceKit
import PersistenceKitSQLite
@testable import LocusKit

/// These tests read only `LocusKitSchema` values, so they carry no
/// `.scratchDirectory` trait and touch no filesystem.
@Suite("Schema upgrade gate: value only")
struct SchemaUpgradeGateTests {

    @Test("schema 24 declares the debt index drop hop")
    func schemaVersionIsTwentyFourWithDebtIndexDropHop() throws {
        #expect(LocusKitSchema.version == 24)
        #expect(LocusKitSchema.supportedUpgradeFloor == 10)
        let migrations = LocusKitSchema.schema.migrations
        #expect(migrations.count == 6)
        let hop = try #require(migrations.last)
        #expect(hop.fromVersion == 23)
        #expect(hop.toVersion == 24)
        #expect(hop.operations.count == 3)
        let droppedNames = hop.operations.compactMap { operation -> String? in
            guard case let .dropIndex(name) = operation else { return nil }
            return name
        }
        #expect(droppedNames == [
            "idx_drawers_span_debt",
            "idx_kg_facts_vector_debt",
            "idx_kg_facts_vector_holders",
        ])
    }

    @Test("upgradePath refuses every version but fresh, floor and current")
    func upgradePathGate() {
        #expect(LocusKitSchema.upgradePath(storedVersion: 0) == .fresh)
        #expect(LocusKitSchema.upgradePath(storedVersion: 10) == .upgrade(from: 10))
        #expect(LocusKitSchema.upgradePath(storedVersion: 19) == .upgrade(from: 19))
        #expect(LocusKitSchema.upgradePath(storedVersion: 20) == .upgrade(from: 20))
        #expect(LocusKitSchema.upgradePath(storedVersion: 21) == .upgrade(from: 21))
        #expect(LocusKitSchema.upgradePath(storedVersion: 22) == .upgrade(from: 22))
        #expect(LocusKitSchema.upgradePath(storedVersion: 23) == .upgrade(from: 23))
        #expect(LocusKitSchema.upgradePath(storedVersion: 24) == .current)
        for found in [1, 9] + Array(11...18) + [25] {
            #expect(LocusKitSchema.upgradePath(storedVersion: found) == .unsupported(found: found))
        }
    }
}
