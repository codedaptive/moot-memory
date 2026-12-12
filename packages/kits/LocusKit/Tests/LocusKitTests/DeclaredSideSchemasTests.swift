// DeclaredSideSchemasTests.swift
//
// A kit opens its schema declaration on a storage instance before its first
// read or write there (settled S-205 item 5). LocusKit owns three declarations
// beside its main schema: `LocusKitFactDerivations` (`fact_derivation_bindings`),
// `LocusKitCanonicalFactValues` (`kg_fact_canonical_values`) and
// `GLKRecallRatings` (`recall_ratings`). GLK applies them with `open` at
// provision; a later open on a fresh storage instance must attach them with
// `openExisting`, or every read of those tables is refused once PersistenceKit
// refuses row operations on undeclared tables.
//
// B1: a reopened estate whose ledger carries all three gets an `openExisting`
//     for each, and its rating reads back.
// B2: a bare estate (no side kit in the ledger) gets none and opens.
// B3: a binding table installed under another kit's namespace (composite
//     hydration) makes `hasProtocolSchema` true with the per-kit ledger at 0.
// B4: a failing `tableExists` is thrown by `hasProtocolSchema`, never read as
//     "no protocol".

import Foundation
import Testing
import PersistenceKit
import PersistenceKitInMemory
import PersistenceKitSQLite
@testable import LocusKit

private struct CatalogUnreachable: Error {}

/// Forwards everything to `base`, records each `openExisting` by kit id, and,
/// when `failingTableExists` is set, throws `CatalogUnreachable` from
/// `tableExists` instead of forwarding.
private final class SideSchemaRecordingStorage: Storage, @unchecked Sendable {
    let base: any Storage
    let failingTableExists: Bool
    private let lock = NSLock()
    private var recorded: [String] = []

    init(base: any Storage, failingTableExists: Bool = false) {
        self.base = base
        self.failingTableExists = failingTableExists
    }

    var attached: [String] { lock.lock(); defer { lock.unlock() }; return recorded }
    private func note(_ kitID: String) { lock.lock(); recorded.append(kitID); lock.unlock() }

    var configuration: EstateConfiguration { base.configuration }
    var rowStore: any RowStore { base.rowStore }
    var blobStore: any BlobStore { base.blobStore }
    var auditLog: any AuditLog { base.auditLog }
    var observer: any StorageObserver { base.observer }
    var datasetStore: any DatasetStore { get throws { try base.datasetStore } }
    var encryptionPending: Bool { base.encryptionPending }
    func open(schema: SchemaDeclaration) async throws { try await base.open(schema: schema) }
    func openExisting(schema: SchemaDeclaration) async throws {
        note(schema.kitID)
        try await base.openExisting(schema: schema)
    }
    func tableExists(_ name: String) async throws -> Bool {
        if failingTableExists { throw CatalogUnreachable() }
        return try await base.tableExists(name)
    }
    func hasNoTables() async throws -> Bool { try await base.hasNoTables() }
    func close() async { await base.close() }
    func captureInventorySnapshot(limits: InventorySnapshotLimits) async throws -> InventorySnapshot {
        try await base.captureInventorySnapshot(limits: limits)
    }
    func currentSchemaVersion() async throws -> Int { try await base.currentSchemaVersion() }
    func currentSchemaVersion(for kitID: String) async throws -> Int {
        try await base.currentSchemaVersion(for: kitID)
    }
    func renameSchemaKit(from oldKitID: String, to newKitID: String) async throws -> SchemaKitRenameOutcome {
        try await base.renameSchemaKit(from: oldKitID, to: newKitID)
    }
    func migrate(to schema: SchemaDeclaration) async throws { try await base.migrate(to: schema) }
    func transaction<T: Sendable>(
        isolation: IsolationLevel,
        _ block: @Sendable (any StorageTransaction) async throws -> T
    ) async throws -> T {
        try await base.transaction(isolation: isolation, block)
    }
    func withBulkWrites<T: Sendable>(_ body: @Sendable () async throws -> T) async throws -> T {
        try await base.withBulkWrites(body)
    }
    func withDeferredCheckpoints<T: Sendable>(
        walPages: Int, _ body: @Sendable () async throws -> T
    ) async throws -> T {
        try await base.withDeferredCheckpoints(walPages: walPages, body)
    }
}

@Suite("A DrawerStore open attaches LocusKit's side declarations; the binding probe reads the catalog",
       .scratchDirectory)
struct DeclaredSideSchemasTests {

    private let sideKitIDs = [
        FactDerivationBindingStore.schemaDeclaration.kitID,
        FactCanonicalValueStore.schemaDeclaration.kitID,
        RecallRating.schema.kitID,
    ]

    /// The binding table under a composite-like kit namespace, so the
    /// per-kit ledger for `LocusKitFactDerivations` stays at 0.
    private var compositeBindingsSchema: SchemaDeclaration {
        SchemaDeclaration(kitID: "TestComposite", version: 1,
                          tables: FactDerivationBindingStore.schemaDeclaration.tables)
    }

    @Test("B1: a reopened estate attaches every side declaration and reads its rating back")
    func aReopenedEstateAttachesEverySideDeclaration() async throws {
        let url = TestStorage.tempURL()
        let updatedAt = Date(timeIntervalSince1970: 1_700_000_000)
        do {
            let first = TestStorage.sqlite(url)
            let store = try await DrawerStore(storage: first, now: updatedAt)
            try await store.upsertRecallRatings([
                RecallRating(drawerID: "drawer-1", rating: 1.5, contests: 3, updatedAt: updatedAt)])
            try await first.open(schema: FactDerivationBindingStore.schemaDeclaration)
            try await first.open(schema: FactCanonicalValueStore.schemaDeclaration)
            await first.close()
        }
        let recording = SideSchemaRecordingStorage(base: TestStorage.sqlite(url))
        let store = try await DrawerStore(storage: recording, now: updatedAt)
        for kit in sideKitIDs {
            #expect(recording.attached.contains(kit), "openExisting for \(kit); got \(recording.attached)")
        }
        let ratings = try await store.recallRatings(ids: ["drawer-1"])
        #expect(ratings["drawer-1"]?.contests == 3)
        #expect(ratings["drawer-1"]?.rating == 1.5)
        #expect(ratings["drawer-1"]?.updatedAt == updatedAt)
    }

    @Test("B2: a bare estate attaches no side declaration and opens")
    func aBareEstateAttachesNoSideDeclaration() async throws {
        let recording = SideSchemaRecordingStorage(base: TestStorage.sqlite(TestStorage.tempURL()))
        _ = try await DrawerStore(storage: recording, now: TestInstant.now)
        for kit in sideKitIDs {
            #expect(!recording.attached.contains(kit), "no openExisting for \(kit); got \(recording.attached)")
        }
    }

    @Test("B3: a binding table under another kit's namespace is the protocol",
          arguments: ["sqlite", "inmemory"])
    func aBindingTableUnderAnotherNamespaceIsTheProtocol(backend: String) async throws {
        let storage: any Storage = backend == "sqlite"
            ? TestStorage.sqlite(TestStorage.tempURL())
            : InMemoryStorage(configuration: EstateConfiguration(estateID: UUID(), backend: .inMemory))
        try await storage.open(schema: compositeBindingsSchema)
        #expect(try await storage.currentSchemaVersion(for: "LocusKitFactDerivations") == 0)
        #expect(try await FactDerivationBindingStore.hasProtocolSchema(storage: storage))
    }

    @Test("B4: a failing table lookup is thrown by the probe")
    func aFailingTableLookupIsThrownByTheProbe() async throws {
        let base = InMemoryStorage(configuration: EstateConfiguration(estateID: UUID(), backend: .inMemory))
        try await base.open(schema: SchemaDeclaration(kitID: "unrelated", version: 1, tables: [
            TableDeclaration(name: "items", columns: [.text("id")], primaryKey: ["id"])]))
        let failing = SideSchemaRecordingStorage(base: base, failingTableExists: true)
        await #expect(throws: CatalogUnreachable.self) {
            _ = try await FactDerivationBindingStore.hasProtocolSchema(storage: failing)
        }
    }
}
