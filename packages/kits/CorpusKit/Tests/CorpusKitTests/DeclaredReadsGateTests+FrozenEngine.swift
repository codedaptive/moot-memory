// DeclaredReadsGateTests: frozen engine tests. The suite and its traits are declared in DeclaredReadsGateTests.swift.

import CorpusKitTestSupport
import Foundation
import Testing
@testable import CorpusKit
import CorpusKitProviders
import PersistenceKit
import PersistenceKitSQLite
import QueueKit
import SQLite3
import Synchronization

extension DeclaredReadsGateTests {
    // MARK: C2
    /// C2 pin. A frozen attached engine opened on a FRESH SQLite instance of a migrated,
    /// indexed estate, wrapped so that only tables registered through that instance can be
    /// read, recalls the same content IDs as the writable engine. Proves the frozen open
    /// (`openExisting` of the attached profile, VectorStore and claims declarations) covers
    /// every table `recall(_:limit:now:)` reads.
    @Test func frozenEngineOnFreshInstanceRecallsOnlyThroughDeclaredTables() async throws {
        let url = Self.scratchURL("declared-reads-engine")
        let source = attachedSource()
        let configuration = try CorpusContentConfiguration(mode: .attached, indexUnit: .wholeContent)
        let query = "harbour anchor lantern"

        let expected = try await indexAttachedEstate(
            url, source: source, configuration: configuration, query: query)
        #expect(!expected.isEmpty, "the writable engine must recall something for the comparison to mean anything")

        let fresh = DeclaringOnlyStorage(inner: try Self.sqliteInstance(url))
        let frozen = try await CorpusContentEngine(
            storage: fresh, configuration: configuration, source: source,
            models: [.deterministic], frozen: true)
        let recalled = try await frozen.recall(query, limit: 10, now: now).map(\.id)
        #expect(recalled == expected)
        await fresh.close()
    }

    /// C2 pin, Swift twin of Rust `readonly_open_over_a_behind_profile_ledger_is_store_unavailable`.
    /// A frozen attached engine opened on a fresh instance of an estate whose
    /// `CorpusKitAttached` ledger row is one version behind the declaration throws the
    /// storage's `openExisting` refusal, which the engine rethrows unchanged:
    /// `StorageError.constraintViolation("frozen schema requires migration: CorpusKitAttached")`.
    /// Rust maps the same refusal to `StoreUnavailable`. The ledger is lowered on a raw
    /// connection, as an estate last written by an older build would carry it, and is
    /// left lowered afterwards: the frozen open upgrades nothing.
    @Test func frozenOpenOverABehindProfileLedgerIsRefused() async throws {
        let url = Self.scratchURL("declared-reads-behind")
        let source = attachedSource()
        let configuration = try CorpusContentConfiguration(mode: .attached, indexUnit: .wholeContent)
        _ = try await indexAttachedEstate(
            url, source: source, configuration: configuration, query: "harbour anchor lantern")

        let kitID = CorpusSchemaProfile.attachedDeclaration.kitID
        let lowered = try await runBlockingTestWork {
            try rawExecute(url,
                "UPDATE _storagekit_migrations SET version = version - 1 WHERE kit_id = '\(kitID)'")
        }
        #expect(lowered == 1, "precondition: the attached profile has one ledger row")

        let fresh = try await runBlockingTestWork { try Self.sqliteInstance(url) }
        do {
            _ = try await CorpusContentEngine(
                storage: fresh, configuration: configuration, source: source,
                models: [.deterministic], frozen: true)
            Issue.record("a frozen open over a behind profile ledger returned an engine")
        } catch let error as StorageError {
            #expect(error == .constraintViolation(detail: "frozen schema requires migration: \(kitID)"))
        } catch {
            Issue.record("frozen open threw \(type(of: error)): \(error); expected StorageError.constraintViolation")
        }
        let ledger = try await fresh.currentSchemaVersion(for: kitID)
        #expect(ledger == CorpusSchemaProfile.attachedDeclaration.version - 1,
                "the refused frozen open must not upgrade the ledger")
        await fresh.close()
    }

    // MARK: C3
    /// C3 pin. When the queue's pending count fails, `reindexRequired(queue:storage:now:)`
    /// throws that error instead of reporting a deferral, and leaves the manifest flag clear.
    @Test func reindexLatchPropagatesAFailedPendingCount() async throws {
        let manifestSchema = SchemaDeclaration(
            kitID: "DeclaredReadsGateManifest", version: 1,
            tables: [TableDeclaration(name: "manifest", columns: [
                .text("key", nullable: false), .text("value", nullable: false)
            ], primaryKey: ["key"])],
            indices: [], migrations: [])
        let storage = try Self.sqliteInstance(Self.scratchURL("declared-reads-latch"))
        try await storage.open(schema: manifestSchema)
        let queue = QueueKit(backend: FailCountBackend())

        await #expect(throws: FailCountBackend.CountRefused.self) {
            try await reindexRequired(queue: queue, storage: storage, now: now)
        }
        let flag = try await storage.rowStore.count(table: "manifest", where: nil)
        #expect(flag == 0, "a failed count must not set the manifest flag")
        await storage.close()
    }

    /// SPEC:1720; Rust twin `latch_returns_the_read_back_count_error_instead_of_deferring`.
    @Test func latchReturnsTheReadBackCountErrorInsteadOfDeferring() async throws {
        let manifestSchema = SchemaDeclaration(
            kitID: "DeclaredReadsReadBackManifest", version: 1,
            tables: [TableDeclaration(name: "manifest", columns: [
                .text("key", nullable: false), .text("value", nullable: false)
            ], primaryKey: ["key"])], indices: [], migrations: [])
        let storage = try Self.sqliteInstance(Self.scratchURL("declared-reads-readback"))
        try await storage.open(schema: manifestSchema)
        let backend = ReadBackFailingBackend()
        let queue = QueueKit(backend: backend)
        await #expect(throws: ReadBackFailingBackend.CountRefused.self) {
            try await reindexRequired(queue: queue, storage: storage, now: now)
        }
        #expect(await backend.calls == 2)
        let jobs = await backend.jobs
        #expect(jobs.count == 1)
        #expect(jobs.first?.streamID == reindexStreamID)
        #expect(try await storage.rowStore.count(table: "manifest", where: nil) == 0)
        await storage.close()
    }
}
