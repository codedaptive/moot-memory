import CorpusKit
import Foundation
import PersistenceKit
import SynapseKit

extension ScopedLSAIndex {
    /// Reclaims legacy estate-wide `lsa-v1` provider data and serving vectors. GeniusLocusKit calls it only
    /// after a pass in which every wing LSA build that ran completed: `maintainScopedLSA`,
    /// or an estate-wide `rebuildDerivedSignals` with no wing scope that rebuilt every
    /// wing first and owed nothing. Repeating it is safe; BM25 is never touched.
    ///
    /// B-30 (CORPUSKIT_SPEC B-30): the first act is to find the `lsa-v1` building
    /// shadow, if an unfinished reclaim left one. A reclaim that goes on to publish
    /// resumes that generation and publishes it instead of beginning another. Any
    /// error after the lookup attempts to abandon the shadow and rethrows the original error.
    ///
    /// Reclaim runs only for a building shadow, an estate-wide provider row, or a
    /// vector row at the serving generation. The registry row stays so a later begin
    /// allocates above every issued number (SYNAPSEKIT_SPEC B-16d, S-288). That row
    /// alone is not reclaim work: treating it as work would issue a new generation
    /// on every GeniusLocusKit maintenance pass.
    public func reclaimEstateLSA() async throws {
        let legacy = "lsa-v1"
        // The Find step of CORPUSKIT_SPEC B-30 precedes every reclaim-work check.
        let building = try await vectors.buildingShadowGenerations()[legacy]
        do {
            let providerTables = ["corpus_provider_basis", "corpus_provider_counts",
                "corpus_provider_count_references", "corpus_provider_vocab", "corpus_provider_coverage"]
            var hasProviderRows = false
            // Read basis first even with a building shadow, so a read failure follows
            // the same abandon-and-rethrow path as other failures after the lookup.
            for table in providerTables {
                let rows = try await storage.rowStore.query(table: table,
                    where: .eq(Column(table: table, name: "model_id"), .text(legacy)),
                    orderBy: [], limit: 1, offset: nil)
                if !rows.isEmpty {
                    hasProviderRows = true
                    break
                }
            }
            if building == nil && !hasProviderRows {
                let serving = try await servingGeneration(legacy)
                // Superseded rows belong to SynapseKit's reclaim; only serving rows
                // signal estate-wide vectors that this reclaim must empty.
                let servingRows = try await storage.rowStore.query(table: "vectors",
                    where: .and([
                        .eq(Column(table: "vectors", name: "model_id"), .text(legacy)),
                        .eq(Column(table: "vectors", name: "generation"), .int(serving))
                    ]), orderBy: [], limit: 1, offset: nil)
                guard !servingRows.isEmpty else { return }
            }
            // A building shadow is resumed: the replace below empties its rows and the
            // publish flips it. Without one, a new shadow is begun.
            if building == nil {
                _ = try await vectors.beginShadowGeneration(modelIDs: [legacy])
            }
            try await vectors.replaceModelVectors(modelID: legacy, [])
            try await vectors.publishShadowGeneration(modelIDs: [legacy])
            for table in providerTables {
                _ = try await storage.rowStore.delete(table: table,
                    where: .eq(Column(table: table, name: "model_id"), .text(legacy)))
            }
        } catch {
            // Only the original error is rethrown; an abandon failure here is dropped.
            _ = try? await vectors.abandonShadowGeneration(modelIDs: [legacy])
            throw error
        }
    }
}
