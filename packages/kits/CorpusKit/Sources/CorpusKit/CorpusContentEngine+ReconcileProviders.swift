// CorpusContentEngine+ReconcileProviders.swift
// Reconciles the configured providers with the estate on open.
import EngramLib
import Foundation
import MootProductIdentity
import IntellectusLib
import OSLog
import PersistenceKit
import PersistenceKitSQLite
import QueueKit
import SubstrateTypes
import SynapseKit
import Synchronization

extension CorpusContentEngine {
    /// Current-runtime provider reconciliation. This is deliberately NOT a
    /// historical schema migration: every current-format engine runs it after
    /// open so adding a provider backfills its missing generation and removing
    /// one releases only CorpusKit's claims and now-unowned artifacts.
    /// Every call first runs the release sweep for tombstones whose vector rows a shared
    /// family kept. It registers the desired set, releases the held claims outside it,
    /// and backfills with that same set, so a lane-1 claim released on a populated
    /// estate is neither re-created nor written (see `claimedLanes`). Reopen/replay is
    /// idempotent.
    public func reconcileConfiguredProviders(now: Date) async throws {
        // The release sweep runs before the early return below, so every open settles the
        // vector rows that tombstones still owe (see `releaseRetainedSharedRows`).
        try await releaseRetainedSharedRows()
        let existing = Set(try await claims.claims(consumer: Self.claimsConsumer))
        let desired = try await desiredClaims(existing: existing)
        if existing == desired,
           try await providerConfigurationStore.generationToken() == providerGenerationToken() {
            return
        }
        for key in desired {
            try await claims.registerClaim(consumer: Self.claimsConsumer, key: key, now: now)
        }
        let stale = existing.filter { !desired.contains($0) }
        var retiredProviders: Set<String> = []
        for key in stale {
            // GLK owns scoped generations and the legacy-to-wing elevator.
            if key.modelID == "lsa-v1" || ["lsa-v1/", "ppmi-v1/", "nmf-v1/"].contains(where: { key.modelID.hasPrefix($0) }) { continue }
            let otherClaimants = try await claims.claimants(key: key)
                .filter { $0 != Self.claimsConsumer }
            try await claims.releaseClaim(consumer: Self.claimsConsumer, key: key)
            if otherClaimants.isEmpty {
                let rows = try await storage.rowStore.query(
                    table: "vectors",
                    where: .and([
                        .eq(Column(table: "vectors", name: "model_id"), .text(key.modelID)),
                        .eq(Column(table: "vectors", name: "vector_index"), .int(Int64(key.vectorIndex)))
                    ]),
                    orderBy: [], limit: nil, offset: nil)
                let exact = rows.compactMap { row -> VectorExactKey? in
                    guard case let .text(version)? = row["model_version"], version == key.modelVersion,
                          case let .text(itemID)? = row["item_id"] else { return nil }
                    return VectorExactKey(
                        itemID: itemID, vectorIndex: key.vectorIndex, modelID: key.modelID)
                }
                try await vectorStore.deleteVectors(keys: exact)
            }
            retiredProviders.insert("\(key.modelID)\u{1F}\(key.modelVersion)")
        }

        // A provider whose persisted basis or counts row names a (modelID,
        // modelVersion) no slot carries any more is retired even when it held
        // no representation claim: a non-default attached slot writes no
        // vector row in the default build (the engram row is the default
        // slot's, the whole-record float row is the sidecar's), so the claims
        // diff alone cannot see it leave.
        let desiredProviders = Set(slots.map {
            "\($0.provider.modelID)\u{1F}\($0.provider.modelVersion)"
        })
        for table in ["corpus_provider_basis", "corpus_provider_counts"] {
            let persisted = try await storage.rowStore.query(
                table: table, where: .isTrue, orderBy: [], limit: nil, offset: nil,
                columns: ["model_id", "model_version"])
            for row in persisted {
                guard case let .text(modelID)? = row["model_id"],
                      case let .text(modelVersion)? = row["model_version"] else { continue }
                if modelID == "lsa-v1" || ["lsa-v1/", "ppmi-v1/", "nmf-v1/"].contains(where: { modelID.hasPrefix($0) }) { continue }
                let encoded = "\(modelID)\u{1F}\(modelVersion)"
                if !desiredProviders.contains(encoded) { retiredProviders.insert(encoded) }
            }
        }

        let desiredModelIDs = Set(slots.map { $0.provider.modelID })
        for encoded in retiredProviders {
            let parts = encoded.split(separator: "\u{1F}", maxSplits: 1).map(String.init)
            guard parts.count == 2 else { continue }
            let modelID = parts[0]
            let modelVersion = parts[1]
            let providerPredicate: StoragePredicate = .and([
                .eq(Column(table: "corpus_provider_basis", name: "model_id"), .text(modelID)),
                .eq(Column(table: "corpus_provider_basis", name: "model_version"), .text(modelVersion))
            ])
            _ = try await storage.rowStore.delete(
                table: "corpus_provider_basis", where: providerPredicate)
            _ = try await storage.rowStore.delete(
                table: "corpus_provider_counts", where: .and([
                    .eq(Column(table: "corpus_provider_counts", name: "model_id"), .text(modelID)),
                    .eq(Column(table: "corpus_provider_counts", name: "model_version"), .text(modelVersion))
                ]))
            _ = try await storage.rowStore.delete(
                table: "corpus_provider_count_references", where: .and([
                    .eq(Column(table: "corpus_provider_count_references", name: "model_id"),
                        .text(modelID)),
                    .eq(Column(table: "corpus_provider_count_references", name: "model_version"),
                        .text(modelVersion))
                ]))
            if !desiredModelIDs.contains(modelID) {
                _ = try await storage.rowStore.delete(
                    table: "corpus_provider_coverage",
                    where: .eq(
                        Column(table: "corpus_provider_coverage", name: "model_id"),
                        .text(modelID)))
            }
        }

        _ = try await trainTrainableSlots(now: now)
        try await vectorStore.beginDeferredIndex()
        _ = try await backfillCoverage(
            now: now, batchSize: 500, parallelism: nil, desiredClaims: desired)
        try await vectorStore.publishResidentIndex()
        // LAST durable write: equality makes future opens O(1). A crash
        // before here safely retries from per-provider coverage.
        try await providerConfigurationStore.markCurrent(
            providerGenerationToken(), now: now)
    }

    func providerGenerationToken() -> String {
        configurationFingerprint() + "|" + slots.map {
            "\($0.provider.modelID)@\($0.provider.modelVersion)=\($0.basisDigest)"
        }.joined(separator: "|")
    }
}
