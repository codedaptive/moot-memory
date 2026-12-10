// AccessFieldRepair.swift
//
// The `mootx01 upgrade` repair that maps every undeclared access value an
// estate holds to a declared one, and writes a drawer, fact or tunnel that is
// secret and public together private, I-22 (LOCUSKIT_SPEC §
// FACT_SOURCE_REGRADE, Upgrade). It also counts the rows it writes into a
// forbidden combination, and every accepted drawer and fact whose post-repair
// trust is outside 3...5 (S-41), even when unchanged. The latter counts add no writes and no
// upgrade step. A drawer it does not write keeps its stored fingerprint here;
// `DrawerFingerprintRefresh` rewrites every stale one after it.
//
// Why a repair: a row stored before the write gate's legal values existed can
// hold a sensitivity field (adjective bits 6-11) between the four tiers or a
// trust field (bits 18-23) above ambient (6). Every peer's inbound seam refuses
// such a row (`FactSourceRegrade.readableAdjective`), counts it as a conflict
// and never repairs it, so it would be refused on every sync for good. The
// repair runs on SQLite estates only; PostgreSQL is forward-only.
//
// The run itself is `backfill` (AccessFieldRepair+backfill.swift); its result
// is `Counts` (AccessFieldRepair+Counts.swift).

import Foundation
import MootProductIdentity
import OSLog
import PersistenceKit
import SubstrateKernel
import SubstrateLib
import SubstrateTypes

/// Maps each drawer, kg_fact and tunnel holding an undeclared access value to
/// the next declared value that is at least as strict, and writes a secret and
/// public row private, once.
public enum AccessFieldRepair {
    /// The actor the repair's events record.
    public static let actor = "mootx01-upgrade"
    /// The audit verb of one repaired row.
    public static let verb = "repairAccessField"
    /// The tables the repair reads, each with its provenance column (drawers
    /// name it `provenance`, the others `provenanceBitmap`).
    static let tables: [(name: String, provenance: String)] = [
        ("drawers", "provenance"), ("kg_facts", "provenanceBitmap"), ("tunnels", "provenanceBitmap"),
    ]

    /// The declared bitmap for `bits`, every other bit unchanged:
    /// - a sensitivity field off the four tiers maps up to the next stricter
    ///   tier (1-15 to 16, 17-31 to 32, 33-47 to 48), and a raw above secret
    ///   (49-63) to secret, the strictest tier;
    /// - a trust field above ambient (7-63) maps to ambient (6), the least
    ///   trusted declared raw;
    /// - when that makes the row secret and public together, its exportability
    ///   becomes private (I-22, `FactSourceRegrade.withoutI22`), the stricter
    ///   value;
    /// - a row that is secret and public together, with every value declared,
    ///   is written private too: every peer's seam refuses it, so it would
    ///   never sync again either.
    /// The same rule holds for drawers, facts and tunnels (LOCUSKIT_SPEC §
    /// FACT_SOURCE_REGRADE, Upgrade). Each mapped field only tightens. A bitmap whose values are all
    /// declared and that is not secret and public is returned unchanged, so a
    /// second run writes nothing.
    public static func declared(_ bits: Int64) -> Int64 {
        guard FactSourceRegrade.unfileableAccess(bits) != nil else { return bits }
        let sensitivity = BitField.extractField(bits, shift: 6, width: 6)
        let tier = FactSourceRegrade.sensitivityTiers.first { $0 >= sensitivity } ?? 48
        var out = BitField.writeField(tier, into: bits, shift: 6, width: 6)
        let trust = BitField.extractField(out, shift: 18, width: 6)
        if !FactSourceRegrade.trustValues.contains(trust) {
            out = BitField.writeField(FactSourceRegrade.trustValues.upperBound, into: out, shift: 18, width: 6)
        }
        return FactSourceRegrade.withoutI22(out)
    }

    /// The reason of one repair event, naming the table and the cause, never
    /// the values: an undeclared value mapped up (with I-22 applied when that
    /// made the row secret and public), or a declared row that was secret and
    /// public written private.
    public static func reason(prior: Int64, table: String) -> String {
        FactSourceRegrade.undeclaredAccess(prior) != nil
            ? "undeclared access value mapped to the next declared value (\(table))"
            : "secret with public exportability written private, I-22 (\(table))"
    }

    /// Whether a written row's bitmaps pass `ForbiddenCombinations.check`,
    /// with the state read from the adjective's state field (bits 0-5), as the
    /// source re-grade reads it. A row whose state raw is undeclared is not
    /// fileable: `backfill` counts it in `forbiddenCombinations` and still
    /// writes the row.
    static func fileable(_ adjective: Int64, operational: Int64, provenance: Int64) -> Bool {
        guard let state = FactSourceRegrade.declaredState(adjective) else { return false }
        do {
            try ForbiddenCombinations.check(state: state, fields: BitmapFields(
                adjective: UInt64(bitPattern: adjective), operational: UInt64(bitPattern: operational),
                provenance: UInt64(bitPattern: provenance)))
            return true
        } catch {
            return false
        }
    }
}
