// CorpusCountsMigrationConvergenceTests: convergence tests. The suite and its traits are declared in CorpusCountsMigrationConvergenceTests.swift.

import Testing
import Foundation
@testable import CorpusKit
import PersistenceKit
import PersistenceKitSQLite
import PersistenceKitInMemory
import QueueKit
import SubstrateTypes
import CorpusKitTestSupport

extension CorpusCountsMigrationConvergenceTests {
    // MARK: - Test B: restore/query behavior equivalent on fresh vs migrated estate
    /// Writes identical v4 term payloads to BOTH a freshly-provisioned v4 estate
    /// and an estate that was migrated from v3. Asserts that `loadTermPayloads`
    /// returns identical output on both — the two paths converge at the read layer.
    ///
    /// This is the "composite schema signature" convergence check: same v4 data
    /// written via the same API must be indistinguishable after the migration step.
    @Test("fresh v4 and migrated v4 produce identical restore/query behavior")
    func freshAndMigratedV4Converge() async throws {
        let termData = [
            (term: "alpha", vector: Self.termVector(seed: 10)),
            (term: "beta",  vector: Self.termVector(seed: 20)),
            (term: "gamma", vector: Self.termVector(seed: 30))
        ]

        // ── Fresh v4 estate ──────────────────────────────────────────────────
        let freshStorage = try Self.sqliteScratch()
        try await freshStorage.migrate(to: CorpusProviderCountsStore.schemaDeclaration)
        let freshStore = CorpusProviderCountsStore(storage: freshStorage)

        // Seed a counts row so the store is in a valid state (the header blob is
        // required to be NOT NULL).
        try await freshStore.upsert(PersistedCounts(
            modelID: modelID, modelVersion: modelVersion,
            counts: Data(), documentCount: 5, vocabSize: 3, updatedAt: now))

        try await freshStore.replaceTermPayloads(
            modelID: modelID, terms: termData, into: freshStorage.rowStore)

        let freshTerms = try await freshStore.loadTermPayloads(modelID: modelID)

        // ── Migrated v4 estate ───────────────────────────────────────────────
        let migratedStorage = try Self.sqliteScratch()
        try await migratedStorage.migrate(to: Self.v3Schema())
        let migratedStore = CorpusProviderCountsStore(storage: migratedStorage)

        // Write the legacy layout (as a fielded estate has).
        let legacyBlob = Data("some-counts-blob".utf8)
        try await migratedStore.upsert(PersistedCounts(
            modelID: modelID, modelVersion: modelVersion,
            counts: legacyBlob, documentCount: 5, vocabSize: 3, updatedAt: now))
        try await migratedStore.replaceVocab(
            modelID: modelID, modelVersion: modelVersion,
            terms: [(term: "old-term", vector: Self.termVector(seed: 99))],
            into: migratedStorage.rowStore)

        // Migrate schema to v4.
        try await migratedStorage.migrate(to: CorpusProviderCountsStore.schemaDeclaration)

        // Apply upgrade step (clears legacy rows, zeroes blob).
        _ = try await migratedStorage.rowStore.delete(table: "corpus_provider_vocab", where: .isTrue)
        _ = try await migratedStorage.rowStore.update(
            table: "corpus_provider_counts",
            values: ["counts": .blob(Data())],
            where: .isTrue)

        // Now write the same v4 term payloads as the fresh estate.
        try await migratedStore.replaceTermPayloads(
            modelID: modelID, terms: termData, into: migratedStorage.rowStore)

        let migratedTerms = try await migratedStore.loadTermPayloads(modelID: modelID)

        // ── Convergence assertion ─────────────────────────────────────────────
        // Both estates must return the same terms after the v4 write. Order is
        // not guaranteed by the store API, so compare as sorted dictionaries.
        // Both estates must carry the same number of terms after the v4 write.
        let freshCount = freshTerms.count
        let migratedCount = migratedTerms.count
        #expect(
            freshCount == migratedCount,
            "fresh v4 and migrated v4 must return the same number of terms (check both count equal \(freshCount))")

        let freshDict = Dictionary(uniqueKeysWithValues: freshTerms.map { ($0.term, $0.vector) })
        let migratedDict = Dictionary(uniqueKeysWithValues: migratedTerms.map { ($0.term, $0.vector) })

        for (term, freshVector) in freshDict {
            guard let migratedVector = migratedDict[term] else {
                Issue.record("term '\(term)' present in fresh estate but absent in migrated estate")
                continue
            }
            #expect(
                freshVector == migratedVector,
                "term '\(term)': fresh vector must equal migrated vector byte-for-byte")
        }

        await freshStorage.close()
        await migratedStorage.close()
    }

    /// deleteAll must clear EVERY layout — v3 vocab AND the v4 pair. The v4
    /// A failure to clear the v4 pair left dictionary/payload rows behind, and the
    /// restore path PREFERS the v4 pair, so the stale vocabulary shadowed the truth.
    @Test("deleteAll clears v3 vocab and the v4 dictionary/payload pair")
    func deleteAllClearsEveryLayout() async throws {
        let storage = try Self.sqliteScratch()
        try await storage.migrate(to: CorpusProviderCountsStore.schemaDeclaration)
        let store = CorpusProviderCountsStore(storage: storage)
        let now = Date(timeIntervalSince1970: 1_700_000_000)

        try await store.upsert(PersistedCounts(
            modelID: "random-indexing-v1", modelVersion: "1",
            counts: Data("blob".utf8), documentCount: 1, vocabSize: 1, updatedAt: now))
        try await store.replaceVocab(
            modelID: "random-indexing-v1", modelVersion: "1",
            terms: [(term: "legacy", vector: Data([9]))], into: storage.rowStore)
        try await store.replaceTermPayloads(
            modelID: "random-indexing-v1",
            terms: [(term: "modern", vector: Data([7]))], into: storage.rowStore)
        // Populated pre-state in BOTH layouts (falsification anchor).
        #expect(try await store.loadTermPayloads(modelID: "random-indexing-v1").count == 1)
        #expect(try await store.loadVocab(modelID: "random-indexing-v1", modelVersion: "1").count == 1)

        try await store.deleteAll()

        #expect(try await store.loadTermPayloads(modelID: "random-indexing-v1").isEmpty,
                "v4 payloads must not survive deleteAll — stale v4 shadows the restore path")
        #expect(try await store.loadVocab(modelID: "random-indexing-v1", modelVersion: "1").isEmpty,
                "v3 vocab must not survive deleteAll")
        let dictRows = try await storage.rowStore.query(
            table: "corpus_provider_term_dictionary", where: .isTrue,
            orderBy: [], limit: nil, offset: nil)
        #expect(dictRows.isEmpty, "dictionary rows must not survive deleteAll")
        await storage.close()
    }
}
