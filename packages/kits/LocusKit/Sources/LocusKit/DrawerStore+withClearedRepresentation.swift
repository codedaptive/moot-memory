// DrawerStore+withClearedRepresentation.swift
//
// `withClearedRepresentation`: the content-derived NULLs every content write carries.

import Foundation
import CryptoKit
import MootProductIdentity
import OSLog
import IntellectusLib
import SubstrateKernel
import SubstrateLib
import SubstrateTypes
import PersistenceKit

extension DrawerStore {
    /// Every content-derived column, all NULL — merged into every UPDATE
    /// whose values touch `content`, so derived text can never outlive the
    /// content it was derived from (the erasure scrub and the content-edit
    /// regeneration trigger). Covers `ssc_facts` (Encoder Rerank Program
    /// §6: a NULL after a content write is the enrichment stage's "needs
    /// facts" predicate) and the subject trio. The matching bits
    /// (19, 27, 28, 29; `factsExtracted` and `factsRejected` are cleared too:
    /// a content write
    /// revokes the prior extraction result) clear through
    /// `DrawerFeatureFlags.clearedOnContentWrite` in the same statement.
    private static let clearedRepresentationValues: [String: TypedValue] = [
        "ssc_facts": .null,
        "subject": .null,
        "subject_pipeline_version": .null,
        "subject_at": .null,
    ]

    /// Merge the content-derived NULLs into a content-writing UPDATE's
    /// value map. Caller values win on key collision by construction (no
    /// caller writes derived columns and content in one statement).
    static func withClearedRepresentation(
        _ values: [String: TypedValue]
    ) -> [String: TypedValue] {
        values.merging(clearedRepresentationValues) { caller, _ in caller }
    }
}
