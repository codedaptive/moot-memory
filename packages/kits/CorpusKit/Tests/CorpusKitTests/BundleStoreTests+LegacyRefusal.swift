// BundleStoreTests: legacy refusal tests. The suite and its traits are declared in BundleStoreTests.swift.

import CorpusKitTestSupport
import Testing
import Foundation
import SubstrateTypes
import CorpusKit
import PersistenceKit
import PersistenceKitInMemory
@testable import PersistenceKitSQLite
import SQLite3

extension BundleStoreTests {
    @Test func storedVersion3EmptyStoreIsRefusedAndUnchanged() async throws {
        try await GlobalTestLock.shared.withSharedLock {
            let storage = try makeScratchStorage()
            try await storage.migrate(to: LegacyCorpusFixtures.legacyBundleStoreV3Declaration)
            let before = try await bundleStoreSnapshot(storage)
            #expect(before.version == 3)
            #expect(before.rows["chunks"]?.isEmpty == true)
            #expect(before.rows["corpus_metadata"]?.isEmpty == true)
            #expect(before.schema.contains { $0[1] == "idx_chunks_hlc" && $0[3].contains("\"hlc\"") })
            await expectLegacyRefusals(storage, version: 3)
            #expect(try await bundleStoreSnapshot(storage) == before)
            await expectLegacyColumnsAbsent(storage)
        }
    }

    @Test func storedVersion3PopulatedStoreIsRefusedAndUnchanged() async throws {
        try await GlobalTestLock.shared.withSharedLock {
            let storage = try makeScratchStorage()
            try await LegacyCorpusFixtures.buildLegacyV3BundleStore(storage: storage)
            let before = try await bundleStoreSnapshot(storage)
            #expect(before.version == 3)
            #expect(before.rows["chunks"]?.count == 2)
            #expect(before.rows["corpus_metadata"]?.count == 2)
            #expect(before.schema.contains { $0[1] == "idx_chunks_hlc" && $0[3].contains("\"hlc\"") })
            await expectLegacyRefusals(storage, version: 3)
            #expect(try await bundleStoreSnapshot(storage) == before)
            await expectLegacyColumnsAbsent(storage)
        }
    }

    @Test func storedVersion4RetiredLayoutIsRefusedWithoutRecreatingChunks() async throws {
        try await GlobalTestLock.shared.withSharedLock {
            let storage = try makeScratchStorage()
            try await storage.migrate(to: SchemaDeclaration(kitID: "CorpusKit", version: 4, tables: []))
            let before = try await bundleStoreSnapshot(storage)
            #expect(before.version == 4)
            #expect(before.schema.isEmpty)
            #expect(before.rows.isEmpty)
            await expectLegacyRefusals(storage, version: 4)
            #expect(try await bundleStoreSnapshot(storage) == before)
            #expect(try await !storage.tableExists("chunks"))
            #expect(try await !storage.tableExists("corpus_metadata"))
        }
    }

    @Test func freshStoreOpensAtVersion5() async throws {
        try await GlobalTestLock.shared.withSharedLock {
            let storage = try makeScratchStorage()
            try await storage.migrate(to: BundleStore.schemaDeclaration)
            #expect(try await storage.currentSchemaVersion(for: "CorpusKit") == 5)
            try await storage.migrate(to: CorpusErasureStore.schemaDeclaration)
            let stamp = HLC(physicalTime: 1_762_300_800_000, logicalCount: 7, nodeID: 1)
            let chunk = Chunk(sourceID: "fresh", startOffset: 0, length: 5, text: "fresh", hlc: stamp)
            let store = BundleStore(storage: storage)
            try await store.insert([chunk], now: Self.storeRowsNow)
            #expect(try await store.get(id: chunk.id)?.hlc == stamp)
        }
    }
}
