// InvertedIndexStore+Open.swift
//
// Opening the store and loading the durable term frequencies and lengths.

import Foundation
import MootProductIdentity
import OSLog
import PersistenceKit

private let logger = Logger(subsystem: MootProductIdentity.Logging.subsystem, category: "CorpusKit.InvertedIndexStore")

extension InvertedIndexStore {

    // MARK: - Open (load persisted state)

    /// Validate the schema is accessible. When `residencyHint == .ramResident`
    /// (the default), term frequencies and document lengths load into RAM at
    /// open. When `residencyHint == .diskBacked`, only table accessibility is
    /// confirmed; data stays on disk and loads on demand inside `buildIndex`.
    public func open() async throws {
        if storage.configuration.residencyHint == .ramResident {
            // ramResident path: load term frequencies and document lengths into heap at open.
            ramTermFreqs = try await loadTermFreqsTransient()
            ramDocLengths = try await loadDocLengthsTransient()
            let docCount = self.ramDocLengths?.count ?? 0
            let termCount = self.ramTermFreqs?.count ?? 0
            logger.info("InvertedIndexStore opened (ramResident): \(docCount) docs, \(termCount) terms")
        } else {
            // verify tables are readable. Data stays on disk.
            let docRows = try await storage.rowStore.query(
                table: "iix_doclens", where: nil, orderBy: [], limit: 1, offset: nil)
            let termRows = try await storage.rowStore.query(
                table: "iix_termfreqs", where: nil, orderBy: [], limit: 1, offset: nil)
            logger.info("InvertedIndexStore opened (diskBacked): tables accessible (docs=\(!docRows.isEmpty), terms=\(!termRows.isEmpty))")
        }
    }

    /// Load term frequencies from storage for `open()` or `buildIndex`.
    /// `open()` retains the result as the RAM mirror; `buildIndex` uses it transiently.
    func loadTermFreqsTransient() async throws -> BM25Weighting.TermFreqTable {
        var tf: BM25Weighting.TermFreqTable = [:]
        let rows = try await storage.rowStore.query(
            table: "iix_termfreqs",
            where: nil
        )
        for row in rows {
            guard
                case .text(let term) = row["term"],
                case .text(let itemID) = row["item_id"],
                case .int(let freq) = row["freq"]
            else { continue }
            tf[term, default: [:]][itemID] = Int(freq)
        }
        return tf
    }

    /// Load document lengths from storage for `open()` or `buildIndex`.
    /// `open()` retains the result as the RAM mirror; `buildIndex` uses it transiently.
    func loadDocLengthsTransient() async throws -> [String: Int] {
        var dl: [String: Int] = [:]
        let rows = try await storage.rowStore.query(
            table: "iix_doclens",
            where: nil
        )
        for row in rows {
            guard
                case .text(let itemID) = row["item_id"],
                case .int(let length) = row["length"]
            else { continue }
            dl[itemID] = Int(length)
        }
        return dl
    }
}
