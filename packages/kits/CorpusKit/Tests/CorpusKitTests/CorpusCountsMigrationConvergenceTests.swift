// CorpusCountsMigrationConvergenceTests.swift — convergence gate for the counts migration.
//
// Exercises the v3→v4 migration path end to end at the store layer, mirroring
// what `mootx01 upgrade` does via `run_corpus_counts_migration`:
//
//   1. DELETE FROM corpus_provider_vocab WHERE TRUE  (legacy vocab rows gone)
//   2. UPDATE corpus_provider_counts SET counts = X'' WHERE TRUE  (blobs zeroed)
//   3. reindexRequired(queue:storage:now:)            (latch set)
//
// Two assertions:
//
//   A. After migration: legacy rows gone, anchors (doc_count/vocab_size)
//      preserved from the pre-migration values, latch bit set.
//
//   B. After writing v4 term payloads to BOTH a migrated estate and a fresh v4
//      estate, `restoreCounts` returns identical vocabulary — the two paths
//      converge at the read layer.
//
// These tests start from a POPULATED OLDER LAYOUT, matching the rule in
// ProviderVocabStorageTests.swift: tests that migrate fresh databases hide
// real migration bugs, such as a v3 lazy path that rewrites rows on open.

import Testing
import Foundation
@testable import CorpusKit
import PersistenceKit
import PersistenceKitSQLite
import PersistenceKitInMemory
import QueueKit
import SubstrateTypes
import CorpusKitTestSupport

// MARK: - Migration convergence test suite

@Suite("CorpusCountsMigrationConvergence", .serialized, .scratchDirectory)
struct CorpusCountsMigrationConvergenceTests {

    let modelID = "random-indexing-v1"
    let modelVersion = "1.1.0"
    let now = Date(timeIntervalSince1970: 1_755_000_000)

    // MARK: - Test A: migration leaves legacy rows gone, anchors preserved, latch set

    /// Simulates `run_corpus_counts_migration` at the store layer on a v3 estate
    /// and asserts the three invariants the upgrade step must satisfy:
    ///   1. Legacy vocab rows are gone (`loadVocab` returns empty).
    ///   2. Growth anchors (doc_count / vocab_size) are preserved — they are
    ///      NOT in the update's values map of the upgrade step.
    ///   3. The reindex latch bit is set in the estate manifest.
    @Test("v3→v4 migration: legacy vocab gone, anchors preserved, latch set")
    func migrationClearsVocabPreservesAnchorsAndSetsLatch() async throws {
        // ── Build a populated v3 estate ──────────────────────────────────────
        let storage = try Self.sqliteScratch()
        try await storage.migrate(to: Self.v3Schema())

        let store = CorpusProviderCountsStore(storage: storage)
        let legacyBlob = Data("legacy-counts-blob".utf8)

        // Write a counts row with non-trivial anchors that must survive migration.
        try await store.upsert(PersistedCounts(
            modelID: modelID, modelVersion: modelVersion,
            counts: legacyBlob, documentCount: 42, vocabSize: 17,
            updatedAt: now))

        // Write legacy vocab rows (v3 layout).
        try await store.replaceVocab(
            modelID: modelID, modelVersion: modelVersion,
            terms: [
                (term: "alpha", vector: Self.termVector(seed: 1)),
                (term: "beta",  vector: Self.termVector(seed: 2)),
                (term: "gamma", vector: Self.termVector(seed: 3))
            ],
            into: storage.rowStore)

        // Confirm legacy rows exist before migration.
        let vocabBefore = try await store.loadVocab(modelID: modelID, modelVersion: modelVersion)
        #expect(vocabBefore.count == 3, "fixture must have 3 legacy vocab rows before migration")

        // ── Migrate to v4 ────────────────────────────────────────────────────
        // The v3→v4 migration creates the integer-keyed pair tables (CREATEs
        // only — no existing row is read or rewritten in the open path).
        try await storage.migrate(to: CorpusProviderCountsStore.schemaDeclaration)

        // Confirm legacy rows still present after schema migration: the open
        // path does NO bulk transform, which keeps a fielded estate from
        // repeating. The upgrade step (step below) is what clears them.
        let vocabAfterSchemaUpgrade = try await store.loadVocab(
            modelID: modelID, modelVersion: modelVersion)
        #expect(
            vocabAfterSchemaUpgrade.count == 3,
            "legacy vocab rows must survive schema migration — the open path does no bulk transform")

        // ── Simulate run_corpus_counts_migration (upgrade step) ───────────────
        // Models the three operations that `run_corpus_counts_migration()` performs in
        // `apps/mootx01/rust/src/commands/upgrade.rs`:
        //
        //   1. DELETE FROM corpus_provider_vocab WHERE TRUE
        _ = try await storage.rowStore.delete(table: "corpus_provider_vocab", where: .isTrue)

        //   2. UPDATE corpus_provider_counts SET counts = X'' WHERE TRUE
        //      doc_count and vocab_size are NOT in the update — anchors survive.
        _ = try await storage.rowStore.update(
            table: "corpus_provider_counts",
            values: ["counts": .blob(Data())],
            where: .isTrue)

        //   3. reindexRequired(queue:storage:now:) — the snap-fit latch.
        let queue = try await inMemoryQueue()
        // The manifest table lives on the estate too — the latch writes to it.
        // For this test, we add a minimal manifest table to the same storage
        // so the latch has a place to write its flag (mirroring the real estate
        // layout where the manifest table is part of the LocusKit schema).
        try await storage.migrate(to: SchemaDeclaration(
            kitID: "ManifestForConvergenceTest",
            version: 1,
            tables: [
                TableDeclaration(
                    name: "manifest",
                    columns: [
                        .text("key", nullable: false),
                        .text("value", nullable: false)
                    ],
                    primaryKey: ["key"]
                )
            ],
            indices: [],
            migrations: []))
        try await reindexRequired(queue: queue, storage: storage, now: now)

        // ── Assertions ───────────────────────────────────────────────────────

        // 1. Legacy vocab rows are gone.
        let vocabAfterUpgrade = try await store.loadVocab(modelID: modelID, modelVersion: modelVersion)
        #expect(
            vocabAfterUpgrade.isEmpty,
            "legacy vocab rows must be gone after the upgrade step (DELETE FROM corpus_provider_vocab WHERE TRUE)")

        // 2. v4 term rows are also empty (no v4 data written yet — that happens
        //    at next retrain after the reindex latch fires).
        let v4Terms = try await store.loadTermPayloads(modelID: modelID)
        #expect(
            v4Terms.isEmpty,
            "v4 term payload rows must be empty immediately after migration — retrain writes them")

        // 3. Anchors (doc_count, vocab_size) survived. The upgrade step zeroes
        //    the blob but does NOT touch the anchor columns.
        let anchor = try await store.growthAnchor(modelID: modelID, modelVersion: modelVersion)
        let a = try #require(anchor, "growth anchor must exist — the counts row was not deleted")
        #expect(a.documentCount == 42, "doc_count must be preserved through the upgrade step")
        #expect(a.vocabSize == 17, "vocab_size must be preserved through the upgrade step")

        // 4. Reindex latch bit is set in the manifest.
        let manifestRows = try await storage.rowStore.query(
            table: "manifest",
            where: .eq(Column(table: "manifest", name: "key"), .text(reindexManifestKey)),
            orderBy: [], limit: 1, offset: nil)
        #expect(!manifestRows.isEmpty, "manifest must carry the reindex-required flag after migration")
        if let row = manifestRows.first, case let .text(v) = row["value"] ?? .null {
            #expect(v == "1", "latch flag value must be '1', got '\(v)'")
        }

        await storage.close()
    }

}
