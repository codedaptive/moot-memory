// CorpusProviderCountsStore+Delete.swift
// Deletes reference records and clears every counts layout.

import PersistenceKit

extension CorpusProviderCountsStore {

    /// A full-corpus provider retrain subsumes its queued deltas. Delete them
    /// in the same transaction that publishes the replacement basis+counts.
    public func deleteReferences(
        modelID: String, modelVersion: String, into rowStore: any RowStore
    ) async throws {
        _ = try await rowStore.delete(
            table: "corpus_provider_count_references",
            where: .and([
                .eq(Column(table: "corpus_provider_count_references", name: "model_id"),
                    .text(modelID)),
                .eq(Column(table: "corpus_provider_count_references", name: "model_version"),
                    .text(modelVersion))
            ]))
    }

    /// Delete one exact identity reference through the caller's transaction.
    /// Delayed admission uses this to consume a training-snapshot marker in
    /// the same commit that advances the corresponding content checkpoint.
    public func deleteReference(
        modelID: String, modelVersion: String, contentID: String,
        into rowStore: any RowStore
    ) async throws {
        _ = try await rowStore.delete(
            table: "corpus_provider_count_references",
            where: .and([
                .eq(Column(table: "corpus_provider_count_references", name: "model_id"),
                    .text(modelID)),
                .eq(Column(table: "corpus_provider_count_references", name: "model_version"),
                    .text(modelVersion)),
                .eq(Column(table: "corpus_provider_count_references", name: "content_id"),
                    .text(contentID)),
            ]))
    }

    /// Delete every counts row. Used by `Corpus.destroyRecallIndex()` so a
    /// destroyed corpus leaves no orphaned counts behind.
    public func deleteAll() async throws {
        try await deleteAll(into: storage.rowStore)
    }

    /// Clear every counts layout through one supplied handle, without opening a transaction.
    func deleteAll(into rowStore: any RowStore) async throws {
        _ = try await rowStore.delete(
            table: "corpus_provider_count_references",
            where: .isTrue
        )
        _ = try await rowStore.delete(
            table: "corpus_provider_counts",
            where: .isTrue
        )
        // ALL term tables — v3 vocab AND the v4 dictionary/payload pair — are
        // this store's state, so a wholesale clear must include every one.
        // Missing any would leave a previous generation's vocabulary behind
        // after destroyRecallIndex or the shared-content migration's
        // derived-state wipe — worse for the v4 pair, which the restore path
        // PREFERS over the blob.
        _ = try await rowStore.delete(
            table: "corpus_provider_vocab",
            where: .isTrue
        )
        _ = try await rowStore.delete(
            table: "corpus_provider_term_dictionary",
            where: .isTrue
        )
        _ = try await rowStore.delete(
            table: "corpus_provider_term_payload",
            where: .isTrue
        )
    }
}
