// CorpusVectorStoreLookup.swift
//
// The one lookup through which every CorpusKit opener holds its VectorStore.
// `Corpus` (both initialisers) and `CorpusContentEngine.init` call it, so every
// opener over one storage instance resolves to one store.

import Foundation
import PersistenceKit
import SynapseKit

/// Resolves a CorpusKit opener's VectorStore through SynapseKit's shared-per-storage
/// lookup, `VectorStore.shared(for:sidecarURL:)`.
///
/// The registry is keyed on the storage INSTANCE, not on the database path. Two
/// `Storage` objects over one file are two keys and two stores. A VectorStore keeps
/// per-instance caches and an open-publish guard over its storage, so two stores
/// over one storage cannot see each other's commits. Every CorpusKit opener over one
/// storage instance must therefore hold the same store.
enum CorpusVectorStoreLookup {

    /// The VectorStore for `storage` at `sidecarURL`, shared with every other holder
    /// of the same storage instance. `sidecarURL` is the sidecar this opener wants the
    /// store bound to: the first opener over a storage binds it, and a later opener
    /// that passes a different one is refused (see Throws).
    ///
    /// - Throws: `CorpusKitError.invalidConfiguration` when `storage` is not a class
    ///   instance (the shared key is the instance identity), or when the storage
    ///   already holds a store opened with a different sidecar. The second case is
    ///   SynapseKit's `storeConfigurationMismatch`, mapped one-to-one; its message is
    ///   carried through unchanged.
    static func shared(storage: any Storage, sidecarURL: URL?) throws -> VectorStore {
        let classStorage = try corpusStorageInstance(storage)
        do {
            return try VectorStore.shared(for: classStorage, sidecarURL: sidecarURL)
        } catch SynapseKitError.storeConfigurationMismatch(let message) {
            throw CorpusKitError.invalidConfiguration(message)
        }
    }
}
