import Foundation
import os
import PersistenceKit
import SubstrateKernel
import SubstrateLib
import SubstrateTypes

/// The source re-grade cascade (LOCUSKIT_SPEC § FACT_SOURCE_REGRADE).
///
/// A fact takes its access policy from its source when it is filed
/// (`KGFact.normalizedForSource`, `addKGFact` callers). A change to any access
/// field of the source afterwards is its own audited event: it re-derives the
/// access fields of every fact whose evidence is that source.
///
/// - **Trigger.** A drawer adjective write whose access fields (`accessMask`,
///   bits 6-23: sensitivity, exportability, trust) differ before and after, so
///   a source made private takes its facts with it. A state or flag change
///   alone (bits 0-5, 24-63) does not trigger it.
/// - **Scope.** Every `kg_facts` row with `sourceDrawerID` equal to the source
///   whose state is active, pending or contested (raw below
///   `RowState.accepted`). When the source write tightens its access
///   (`tightens(prior:after:)`), its accepted facts are in scope too
///   (LOCUSKIT_SPEC § FACT_SOURCE_REGRADE, Scope, Accepted facts): each one the re-grade would tighten leaves accepted for contested
///   (the cookbook §9.3 edge `δ(accepted, mutate.contest) = contested`), with
///   its own audit event, and then takes the stricter of its own access and
///   the source's on each field (`stricter(fact:source:)`), so it never
///   widens. An accepted
///   fact is audit-grade: S-1 and S-4 bind its trust and sensitivity, so the
///   source's access is never written onto it while it is accepted, and the
///   tightening is never refused for its sake. A relaxing write never touches
///   an accepted fact. Retired rows (superseded, decayed, withdrawn, expired,
///   rejected, tombstoned) keep what they have: they are not served, and a
///   refresh that inherits a withdrawn id never revives the row. Every
///   written fact is active, pending or contested, so the only invariant a
///   re-grade can meet is I-22, which a source admitted by the gate already
///   satisfies: a local re-grade is never refused.
/// - **What it writes.** The fact's access fields, adjective bits 6-23
///   (`accessMask`: sensitivity, exportability, trust), become the stricter on
///   each field of the source's (`regraded(fact:source:)`) and the fact's
///   filed-access floor (`floor(operational:adjective:source:)`;
///   LOCUSKIT_SPEC § FACT_SOURCE_REGRADE, Floor): a tightening reaches every fact, and a relaxation lowers
///   a fact as far as its source, except on the fields this device filed it
///   stricter than its source, which stop at the floor. A demoted accepted fact
///   instead takes the stricter of its own and the source's access. The whole
///   triple is re-derived whichever field changed: a fact that kept an older
///   exportability next to a newly secret sensitivity would break I-22;
///   `stricter` keeps I-22 by filing public only when both sides are. Besides
///   a demotion's state field (bits 0-5) and the floor, bits 24-63 of the
///   adjective, the rest of the operational bitmap (review bit 15 included),
///   provenance and every other column are never written. A fact already
///   equal is not written, unless its floor alone needs recording (Floor).
/// - **Floor (LOCUSKIT_SPEC § FACT_SOURCE_REGRADE, Floor).** KGFact operational bits 17-36
///   (`KGFact.accessFloorMask`) record, per access field, the value this
///   device filed the fact with where it filed it stricter than its source. A
///   field with no floor holds its laxest value (`laxestAccess`: sensitivity
///   normal, exportability public, trust raw 0), so the merge passes it
///   through and the fact follows its source both ways there. An unrecorded
///   floor reads as the fields where the fact is stricter than its source
///   before the write (`stricterFields(_:than:)`); the first re-grade to read
///   it records it, in a write of its own when the access is left equal and
///   a field is floored. An arriving fact's floor is the stricter of
///   the sender's floor and the fields where it is filed stricter than its
///   held source (`normalizedArrival`). A demoted fact's floor is the access
///   it held while accepted, on every field (LOCUSKIT_SPEC §
///   FACT_SOURCE_REGRADE, Floor, Demoted).
/// - **Audit.** One event per written fact, verb `regradeFromSource`, and
///   before it, for a demoted fact, one `contestFromSourceRegrade` event that
///   moves the state field, records the floor and names the source change.
///   Each event's operational bitmaps show the floor it recorded. The demotion
///   event is admitted by the write gate (`demotionEvent`; LOCUSKIT_SPEC §
///   FACT_SOURCE_REGRADE, Scope, Accepted facts):
///   `AuditGate.admit` on verb `contest`, the lifecycle table's
///   `(accepted, contest)` edge, with the event name `contestFromSourceRegrade`
///   and its reason, against `demotionVocabulary`, which declares the floor
///   bits. The floor repair (`LaxFactRegrade.reDerivedFloor`) keys on that
///   name. The written row passes the same table check through
///   `demoted(_:operational:provenance:)` (LOCUSKIT_SPEC § FACT_SOURCE_REGRADE,
///   Scope, Accepted facts). The derivation
///   receiver's contested-agrees rule (`KGFact.storedAccessAgrees`) reads the
///   stored state alone, not the event. The re-grade event is admitted through
///   `AuditGate.admit` on verb `mutate`, event name `regradeFromSource`, against
///   the same `demotionVocabulary`, so its writes include the floor it records.
///   It moves no state: active, pending or contested stays as it is; an accepted
///   fact is demoted to contested first. `mutate` self-loops on all four
///   Cluster-A states, and `coveredFacts` selects no Cluster-B or Cluster-C facts.
///   The declared-state guard runs first; the gate checks the written bitmap's
///   forbidden combinations and each written value. Its after bitmaps must
///   equal the row to be stored, and the event ID is the gate's content ID.
///   The `setSubject` custody event keeps its own builder. The anchor is the
///   source's udc and QID, as `acceptKGFact` uses. Every event carries
///   its own HLC: the audit cursor (`AuditLog.iterate(after:)`) is exclusive
///   across ties, so events that shared a stamp could be skipped at a page
///   boundary.
enum FactSourceRegrade {
    /// The audit verb of a re-grade event.
    static let verb = "regradeFromSource"
    /// The audit verb of a demotion: an accepted fact moved to contested by a
    /// tightening of its source (LOCUSKIT_SPEC § FACT_SOURCE_REGRADE, Scope,
    /// Accepted facts).
    static let demotionVerb = "contestFromSourceRegrade"
    /// The actor a receiving device records on a re-grade it applies at the inbound seam.
    static let inboundActor = "inbound-sync"
    /// State field, adjective bits 0-5 (cookbook §2.3).
    static let stateField: Int64 = 63
    /// The access fields: adjective bits 6-23 (sensitivity 6-11,
    /// exportability 12-17, trust 18-23). A change in any of them is a
    /// re-grade, and a re-grade copies all of them from the source.
    static let accessMask: Int64 = (1 << 24) - (1 << 6)
    /// The canonical raws of the four sensitivity tiers (bits 6-11): normal,
    /// elevated, restricted, secret.
    static let sensitivityTiers: [Int64] = [0, 16, 32, 48]
    /// The declared trust raws (bits 18-23): verbatim (0) to ambient (6), the
    /// `Trust` cases and the gate's legal values for the trust slot. A raw
    /// above 6 is declared nowhere: the default recall filters and the typed
    /// reader both read it as least trusted (ambient), and no write path admits
    /// one (LOCUSKIT_SPEC § FACT_SOURCE_REGRADE, Receiver, Refusals).
    static let trustValues: ClosedRange<Int64> = 0...6

}
