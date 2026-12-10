import Testing
import Foundation
import SubstrateTypes
import PersistenceKit
import PersistenceKitSQLite
import PersistenceKitInMemory
@testable import CorpusKit
import CorpusKitProviders
import CorpusKitTestSupport

// MARK: - InvertedIndexStore persistence round-trip tests
@Suite("InvertedIndexStore — persistence round-trip on InMemory and SQLite", .serialized, .scratchDirectory)
struct InvertedIndexStoreTests {
    @Test("Indexing writes exactly one row per distinct term and one length row per item",
          arguments: IndexStoreBackend.allCases)
    func indexWritesExactRows(_ backend: IndexStoreBackend) async throws {
        let (storage, store) = try await makeStore(backend)
        defer { Task { await storage.close() } }

        try await store.index(itemID: "doc-1", tokens: Self.doc1V1)
        try await store.index(itemID: "doc-2", tokens: Self.doc2)

        #expect(try await termFreqRows(storage) == Self.firstIndexTermFreqs)
        #expect(try await docLenRows(storage) == Self.firstIndexDocLens)
    }

    /// Run under both residencies: `.ramResident` answers top-k from the RAM
    /// mirror, so a stale "gamma" left in the mirror would surface doc-1;
    /// `.diskBacked` answers from the durable rows.
    @Test("Re-indexing an item replaces exactly its rows and leaves the others",
          arguments: IndexStoreBackend.allCases, [ResidencyHint.ramResident, .diskBacked])
    func reIndexReplacesExactRows(_ backend: IndexStoreBackend, residency: ResidencyHint) async throws {
        let (storage, store) = try await makeStore(backend, residency: residency)
        defer { Task { await storage.close() } }

        try await store.index(itemID: "doc-1", tokens: Self.doc1V1)
        try await store.index(itemID: "doc-2", tokens: Self.doc2)
        // Build once first, so a stale cache would be what the later query reads.
        #expect(Set(try await store.topK(queryTerms: ["gamma"], k: 10).map(\.itemID)) == ["doc-1", "doc-2"])

        try await store.index(itemID: "doc-1", tokens: Self.doc1V2)

        #expect(try await termFreqRows(storage) == Self.reIndexTermFreqs)
        #expect(try await docLenRows(storage) == Self.reIndexDocLens)
        // doc-1 no longer holds "gamma": only doc-2 answers it.
        #expect(try await store.topK(queryTerms: ["gamma"], k: 10).map(\.itemID) == ["doc-2"])
        #expect(try await store.documentCount() == 2)
    }

    @Test("Re-indexing an item with no tokens leaves it no rows", arguments: IndexStoreBackend.allCases)
    func reIndexWithNoTokensClearsItem(_ backend: IndexStoreBackend) async throws {
        let (storage, store) = try await makeStore(backend)
        defer { Task { await storage.close() } }

        try await store.index(itemID: "doc-1", tokens: Self.doc1V1)
        try await store.index(itemID: "doc-2", tokens: Self.doc2)
        try await store.index(itemID: "doc-1", tokens: [])

        #expect(try await termFreqRows(storage) == [
            TermFreqRow("beta", "doc-2", 1), TermFreqRow("gamma", "doc-2", 1)
        ])
        #expect(try await docLenRows(storage) == [DocLenRow("doc-2", 2)])
        #expect(try await store.topK(queryTerms: ["alpha"], k: 10).isEmpty)
    }

    @Test("Indexing one item twice in one transaction leaves the second version's rows",
          arguments: IndexStoreBackend.allCases)
    func sameItemTwiceInOneTransaction(_ backend: IndexStoreBackend) async throws {
        let (storage, store) = try await makeStore(backend)
        defer { Task { await storage.close() } }

        try await store.index(itemID: "doc-2", tokens: Self.doc2)
        let doc1V1 = Self.doc1V1, doc1V2 = Self.doc1V2
        try await storage.transaction(isolation: .serializable) { txn in
            try await store.index(itemID: "doc-1", tokens: doc1V1, into: txn.rowStore)
            try await store.index(itemID: "doc-1", tokens: doc1V2, into: txn.rowStore)
        }
        await store.invalidate()

        #expect(try await termFreqRows(storage) == Self.reIndexTermFreqs)
        #expect(try await docLenRows(storage) == Self.reIndexDocLens)
        #expect(try await store.topK(queryTerms: ["gamma"], k: 10).map(\.itemID) == ["doc-2"])
    }

    /// CORPUSKIT_INTERFACE's joined-transaction rollback contract: after invalidation,
    /// no rolled-back index is served. Rust twin: `an_index_built_during_a_rolled_back_transaction_is_not_served_after_it`.
    @Test("an index built during a rolled-back transaction is not served afterwards",
          arguments: [ResidencyHint.ramResident, .diskBacked])
    func rolledBackIndexIsNotServed(residency: ResidencyHint) async throws {
        let (storage, store) = try await makeStore(.inMemory, residency: residency)
        defer { Task { await storage.close() } }
        try await store.index(itemID: "kept", tokens: ["stable", "words"])
        do {
            try await storage.transaction(isolation: .serializable) { txn -> Void in
                try await store.index(itemID: "phantom-doc", tokens: ["phantom", "words"], into: txn.rowStore)
                #expect(try await store.topK(queryTerms: ["phantom"], k: 5).count == 1)
                throw IndexRollback()
            }
            Issue.record("the transaction must roll back")
        } catch is IndexRollback {
        }
        await store.invalidate()
        #expect(try await store.topK(queryTerms: ["phantom"], k: 5).isEmpty)
        #expect(try await store.topK(queryTerms: ["stable"], k: 5).count == 1)
    }

}
