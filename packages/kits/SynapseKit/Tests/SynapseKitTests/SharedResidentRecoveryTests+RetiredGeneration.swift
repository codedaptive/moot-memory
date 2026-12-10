// SharedResidentRecoveryTests+RetiredGeneration.swift
//
// The serving float lane and graph through a retired-generation delete (B-16a).
//
// Root (with a Rust twin of the same snake_case name):
//   retiredGenerationDeleteKeepsServingLanes
//
// Shared fixtures (the rig, `RecoveryStorage`, `ScriptedObserver`, install
// receipts): SynapseKitTestSupport+*.swift. The suite and its traits:
// SharedResidentRecoveryTests.swift.

import Testing
import EngramLib
import Foundation
import PersistenceKit
import PersistenceKitSQLite
@testable import SynapseKit

extension SharedResidentRecoveryTests {
    /// A delete notification resolved to a non-serving generation touches no serving
    /// lane. After a publish to generation 1, reclaim deletes the retired
    /// generation-0 rows; the serving float index and HNSW graph stay resident and the
    /// next query is served by the same graph, with no rebuild. Both install paths
    /// drop lanes before the install probe reports a change, so once every retired
    /// delete has been reported the lane state is final.
    /// Falsified by a retired-generation delete that drops every lane: the graph is
    /// then absent at the resident-graph assertion.
    @Test(.timeLimit(.minutes(1)))
    func retiredGenerationDeleteKeepsServingLanes() async throws {
        let storage = try SQLiteStorage(configuration: EstateConfiguration(
            estateID: UUID(),
            backend: .sqlite(url: scratchURL("synapsekit-retired-delete", "sqlite3"), busyTimeout: 5.0),
            residencyHint: .ramResident))
        try await storage.open(schema: VectorStore.schemaDeclaration)
        let store = VectorStore(storage: storage, hnswThreshold: 4)
        try await store.addPayloads(floatInputs((0..<8).map {
            FloatRow(item: "old-\($0)", vector: [Float($0 + 1), 1, Float($0 % 2), 0.25])
        }))
        _ = try await store.beginShadowGeneration(modelIDs: [floatModelID])
        try await store.addPayloads(floatInputs((0..<8).map {
            FloatRow(item: "new-\($0)", vector: [0.25, Float($0 % 2), 1, Float($0 + 1)])
        }))
        try await store.publishShadowGeneration(modelIDs: [floatModelID])

        let probe: [Float] = [0.25, 1, 1, 8]
        _ = try await store.findNearestFloat(probe: probe, modelID: floatModelID, limit: 3)
        #expect(await store.lastServedGraphGeneration(for: floatModelID) == 1, "setup: the generation-1 graph must serve")
        #expect(await store.hnswIndexResident(for: floatModelID), "setup: the serving graph must be resident")
        #expect(await store.floatIndexResident(for: floatModelID), "setup: the serving float index must be resident")
        let builds = await store.hnswBuildCount[floatModelID] ?? 0

        let retiredRows = try await storage.rowStore.query(
            table: "vectors", where: .eq(Column(table: "vectors", name: "generation"), .int(0)),
            orderBy: [], limit: nil, offset: nil)
        var pending = Set(retiredRows.compactMap { committedKey(of: $0.values) })
        #expect(pending.count == 8, "setup: every generation-0 row must be committed")

        let (deliveries, delivery) = AsyncStream<TableChange>.makeStream()
        await store._setResidentNotificationInstallProbe { changes in
            for change in changes { delivery.yield(change) }
        }
        let reclaimed = try await store.reclaimSupersededGenerations(batchLimit: nil)
        #expect(reclaimed[floatModelID] == 8, "reclaim must delete the eight retired rows")
        for await change in deliveries where change.event == .delete {
            if let key = change.rowKey { pending.remove(key) }
            if pending.isEmpty { break }
        }
        #expect(pending.isEmpty, "every retired delete must reach the install probe")

        #expect(await store.hnswIndexResident(for: floatModelID), "a retired-generation delete must leave the serving graph resident")
        #expect(await store.floatIndexResident(for: floatModelID), "a retired-generation delete must leave the serving float index resident")
        let hits = try await store.findNearestFloat(probe: probe, modelID: floatModelID, limit: 3)
        #expect(hits.allSatisfy { $0.itemID.hasPrefix("new-") && $0.generation == 1 }, "only serving rows are served; got \(hits.map(\.itemID))")
        #expect(await store.lastServedGraphGeneration(for: floatModelID) == 1, "the next query must be served by the generation-1 graph")
        #expect(await store.hnswBuildCount[floatModelID] ?? 0 == builds, "the next query must use the kept graph, not a rebuilt one")
    }
}
