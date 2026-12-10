// ProviderVocabStorageTests.swift
//
// Term-keyed provider vocabulary storage.
//
// Every test here starts from a POPULATED OLDER LAYOUT, never a fresh
// database. A fresh estate gets the current schema by construction, so no
// upgrade path runs, and a migration that cannot work on a fielded estate would
// still pass a full green suite.

import Testing
import Foundation
import CorpusKit
import PersistenceKit
import PersistenceKitSQLite
import SynapseKit
import CorpusKitTestSupport

@Suite("ProviderVocabStorage", .serialized, .scratchDirectory)
struct ProviderVocabStorageTests {

    let modelID = "random-indexing-v1"
    let modelVersion = "1.1.0"
    let now = Date(timeIntervalSince1970: 1_750_000_000)

    /// An estate created before the term table gains it on migrate, keeps its
    /// existing counts row untouched, and can then store and read back terms.
    @Test("upgraded estate: gains the term table without disturbing the counts row")
    func upgradedEstateGainsTermTable() async throws {
        let storage = try scratch()
        try await storage.migrate(to: legacySchemaV2)

        // Populate the legacy layout, as a fielded estate has.
        let legacyStore = CorpusProviderCountsStore(storage: storage)
        let legacyBlob = Data("legacy-serialized-counts".utf8)
        try await legacyStore.upsert(PersistedCounts(
            modelID: modelID, modelVersion: modelVersion,
            counts: legacyBlob, documentCount: 7, vocabSize: 3, updatedAt: now))

        // Upgrade.
        try await storage.migrate(to: CorpusProviderCountsStore.schemaDeclaration)

        // The pre-existing counts row is untouched — this is the property that
        // makes the migration safe to run on a multi-gigabyte estate.
        let reloaded = try await legacyStore.load(modelID: modelID, modelVersion: modelVersion)
        #expect(reloaded?.counts == legacyBlob)
        #expect(reloaded?.documentCount == 7)

        // No term rows yet: an upgraded estate must report empty so callers
        // fall back to the legacy blob rather than concluding "no vocabulary".
        let before = try await legacyStore.loadVocab(modelID: modelID, modelVersion: modelVersion)
        #expect(before.isEmpty)

        // And the new table works.
        let terms = [(term: "alpha", vector: vector(seed: 1)),
                     (term: "beta", vector: vector(seed: 2))]
        try await legacyStore.replaceVocab(
            modelID: modelID, modelVersion: modelVersion,
            terms: terms, into: storage.rowStore)

        let after = try await legacyStore.loadVocab(modelID: modelID, modelVersion: modelVersion)
        #expect(after.count == 2)
        #expect(Dictionary(uniqueKeysWithValues: after.map { ($0.term, $0.vector) })
                == Dictionary(uniqueKeysWithValues: terms.map { ($0.term, $0.vector) }),
                "term vectors must round-trip byte-for-byte")
        await storage.close()
    }

    /// Two provider keys do not see each other's vocabulary.
    @Test("vocabulary is scoped per provider key")
    func vocabIsScopedPerProvider() async throws {
        let storage = try scratch()
        try await storage.migrate(to: legacySchemaV2)
        try await storage.migrate(to: CorpusProviderCountsStore.schemaDeclaration)
        let store = CorpusProviderCountsStore(storage: storage)

        try await store.replaceVocab(
            modelID: "ppmi-v1", modelVersion: modelVersion,
            terms: [(term: "shared-term", vector: vector(seed: 9))],
            into: storage.rowStore)
        try await store.replaceVocab(
            modelID: modelID, modelVersion: modelVersion,
            terms: [(term: "shared-term", vector: vector(seed: 1))],
            into: storage.rowStore)

        let ri = try await store.loadVocab(modelID: modelID, modelVersion: modelVersion)
        let ppmi = try await store.loadVocab(modelID: "ppmi-v1", modelVersion: modelVersion)
        #expect(ri.count == 1 && ppmi.count == 1)
        #expect(ri[0].vector != ppmi[0].vector,
                "the same term under two providers must hold two distinct vectors")
        await storage.close()
    }

    /// A wholesale clear must not leave a previous generation's terms behind.
    @Test("deleteAll clears the term table too")
    func deleteAllClearsVocab() async throws {
        let storage = try scratch()
        try await storage.migrate(to: legacySchemaV2)
        try await storage.migrate(to: CorpusProviderCountsStore.schemaDeclaration)
        let store = CorpusProviderCountsStore(storage: storage)

        try await store.replaceVocab(
            modelID: modelID, modelVersion: modelVersion,
            terms: [(term: "doomed", vector: vector(seed: 4))],
            into: storage.rowStore)
        try await store.deleteAll()

        let loaded = try await store.loadVocab(modelID: modelID, modelVersion: modelVersion)
        #expect(loaded.isEmpty,
                "stale terms would outlive the counts row they belong to")
        await storage.close()
    }

}

// MARK: - Provider decomposition round-trip

import CorpusKitProviders
