// Corpus+InitStorageModel.swift
//
// The single-provider initializer `init(storage:model:)`.

import ConvergenceKit
import ConvergenceKitFederation
import EngramLib
import Foundation
import MootProductIdentity
import IntellectusLib
import OSLog
import PersistenceKit
import PersistenceKitSQLite
import Synchronization
import QueueKit
import SubstrateLib
import SubstrateML
import SubstrateTypes
import SynapseKit

extension Corpus {
    /// Construct a single-provider Corpus against a PersistenceKit Storage.
    ///
    /// This is the N=1 entry point. It delegates to `init(storage:models:)`
    /// with a one-element model set, so a single-provider corpus is just the
    /// degenerate case of the N-provider corpus — ONE code path, not two — and
    /// behaves byte-identically to the single-provider
    /// implementation. The production default remains a single provider; this
    /// init's signature is PRESERVED so every existing call site compiles
    /// unchanged (the N-provider back-compat mandate).
    ///
    /// - Parameters:
    ///   - storage: A PersistenceKit Storage instance. Both the
    ///     BundleStore and VectorStore schemas are applied here; if the
    ///     same storage is shared with other kits their schemas must be
    ///     applied separately before or after this call.
    ///   - model: Embedding model selection. Defaults to `.deterministic`
    ///     (no model asset required).
    public init(storage: any Storage, model: EmbeddingModel = .default) async throws {
        try await self.init(storage: storage, models: [model])
    }
}
