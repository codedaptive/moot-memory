// DrawerStore.swift
//
// Storage for the MemPalace surface, backed by PersistenceKit. The store
// is built on PersistenceKit's Storage protocol, and two things follow for
// the type, which is spread over this file and its DrawerStore+*.swift
// extensions:
//
//   1. Every storage-touching method is async. The store is driven by a long-lived
//      agent (the MCP-server waiter) that fields concurrent
//      operations across many tables; a synchronous, blocking store
//      would serialize that waiter. async on Storage lets the
//      backend actor interleave, while PersistenceKit's transaction
//      boundary still gives per-operation atomicity where the audit
//      discipline requires it.
//
//   2. The schema, the append-only audit triggers, and the bit-range
//      functional indices live in LocusKitSchema as PersistenceKit
//      primitives. No part of the type issues CREATE TABLE, CREATE INDEX,
//      ALTER TABLE, or CREATE TRIGGER text or makes raw sqlite3 calls.
//
// DrawerStore is an actor: the actor, not the caller, owns its concurrency.
// Per-operation atomicity for the mutate-plus-audit paths uses
// storage.transaction, which acquires the write lock for the duration of
// the closure.
//
// This file passes 150 lines because the type's stored properties and its
// designated `init` (95 lines with its doc), which stay in the actor body,
// sit under this header and the imports; the init is not split under the
// small-files conversion's no-logic-change rule.
//
// Date columns are TEXT ISO8601 (PersistenceKit maps .timestamp to TEXT,
// per the MOOTx01 fleet rule). Capture paths thread the caller's `now` for
// stored timestamps and observer writes. Some other entry points retain
// wall-clock defaults; duration-only telemetry reads its own clock.

import Foundation
import CryptoKit
import MootProductIdentity
import OSLog
import IntellectusLib
import SubstrateKernel
// ─────────────────────────────────────────────────────────────────
// DO NOT REIMPLEMENT SUBSTRATE MATH.
// Substrate primitives are conformance-gated across both ports; a local copy drifts.
// ─────────────────────────────────────────────────────────────────
import SubstrateLib
import SubstrateTypes
import PersistenceKit

public actor DrawerStore {

    let storage: any Storage
    var sourceMutationObserver: (any DrawerSourceMutationObserver)?
    /// The optional source snapshotted by derivation filters and status counts.
    var factDerivationAcceptanceSource: (any FactDerivationAcceptanceSource)?

    /// The HLC clock this store stamps audit events with: the estate's
    /// clock (`EstateClock.shared(estateText:)`), shared with the inbound
    /// seam and the upgrade backfills, so all of the estate's audit stamps
    /// come from one generator. A `nil` argument to `init` means "I am top":
    /// the shared clock is seeded from the open's `now` (a standalone LocusKit
    /// estate); a supplied generator means "I am a holder, stamped by GLK's
    /// one estate-wide maker": the shared clock takes the injected node and
    /// advances to at least its state (`EstateClock.install`). An
    /// estate with no stored `estate_uuid` gets a clock of its own. Every
    /// audit stamp the store draws itself comes from it (reanchor's node rows
    /// are stamped by their own `NodeStore` clock); an event a caller appends
    /// carries the caller's stamp (callers draw it with `drawAuditStamp`). A
    /// write draws its stamps before it appends, so a refused write draws one
    /// that is never appended, and a re-grade reserves its event count plus a
    /// margin of `regradeStampMargin`, the unused rest also never appended;
    /// `drawAuditStamp` draws one per call.
    let hlc: EstateClock

    /// The write-gate vocabulary for this estate, validated and frozen once
    /// at open. Every gated write is admitted against it; it never changes
    /// after init.
    let vocabulary: Vocabulary

    /// This estate's uuid, read from the manifest once at open and held
    /// for stamping audit events. The manifest stores it as a string;
    /// it is parsed to a UUID here so the write path never re-parses.
    let estateUuid: UUID

    /// Construct against a Storage and open the LocusKit schema, then attach
    /// the side declarations the ledger already carries
    /// (`attachSideDeclarations`). The schema open is idempotent:
    /// re-opening an existing estate is a no-op for tables, generated
    /// columns, triggers, and indices.
    /// v1 manifest defaults are populated on first open (each key is
    /// inserted only when absent, so values written on a prior open stay).
    ///
    /// - Parameter hlc: an injected generator from the top entity (holder
    ///   mode): the estate's shared clock takes the injected node and
    ///   advances to at least its state; or `nil` for top mode: the shared
    ///   clock, node `EstateClock.nodeID(estateText:)` of the stored
    ///   estate uuid, seeded from `now`. With no stored estate
    ///   uuid the store's clock is its own, node 0 unless injected.
    /// - Parameter now: the instant this open runs at. A non-frozen
    ///   open stamps the manifest `created_at` / `last_modified` on first
    ///   open (kept on later ones); in top mode (`hlc == nil`) it seeds the clock.
    ///   `now` has no default: every caller passes its instant
    ///   (`Estate.create`, `Estate.open`, both backfill `run`s and
    ///   `TwentyRowEstateFixture.drawerCount(of:now:)` forward their caller's
    ///   `now`).
    public init(
        storage: any Storage, hlc: HLCGenerator? = nil, frozen: Bool = false, now: Date
    ) async throws {
        self.storage = storage
        if frozen { try await storage.openExisting(schema: LocusKitSchema.schema) }
        else { try await storage.open(schema: LocusKitSchema.schema) }
        try await Self.attachSideDeclarations(storage: storage)
        // Stored-property init order matters: vocabulary, then the
        // manifest, then the estate uuid read back from it, then the
        // clock keyed on that uuid. The manifest population is a static
        // helper so it runs before the `let` stored properties are set.
        // Freeze the write-gate vocabulary once (freeze-at-instantiation).
        switch LocusKitVocabulary.frozen() {
        case .success(let v): self.vocabulary = v
        case .failure(let e):
            throw LocusKitError.invalidContent(
                "LocusKit vocabulary failed to freeze: \(e)")
        }
        // Manifest must exist before estate identity is read: populate
        // first (writes estate_uuid once if absent), then resolve the
        // estate uuid from it, then derive the maker node id from that
        // same value. This keeps the store's stamping uuid, the manifest
        // uuid, and the HLC maker node id consistent on first open. The
        // manifest stamps come from `now`, which the caller passes, so this
        // init itself reads no wall clock.
        if !frozen { try await Self.populateV1ManifestDefaults(storage: storage, now: now) }
        // Resolve the estate identity once, distinguishing two cases that
        // must NOT be conflated:
        //   • ABSENT manifest value (fresh estate, key never written) →
        //     the legitimate fresh-estate path. populate guarantees the
        //     key is present on a normal open, so `.absent` here means a
        //     genuinely empty/unseeded manifest, not corruption.
        //   • PRESENT-but-malformed UUID (non-parseable text — wrong
        //     length, bad characters, truncation) → data corruption. We
        //     throw `corruptStoredValue` rather than fabricating a random
        //     UUID / node 0, which would silently mask the corruption.
        // A single read+classify keeps the estate uuid and the HLC maker
        // node id derived from the SAME manifest value, so they can never
        // disagree.
        let identity = try await Self.classifyEstateUuid(storage: storage)
        switch identity {
        case .present(let uuid, _):
            self.estateUuid = uuid
        case .absent:
            if frozen { throw EstateError.substrateUnavailable("frozen estate has no persisted identity") }
            // Fresh estate: no persisted identity to honour. Mint one for
            // this store's stamping. A corrupt value never reaches here.
            self.estateUuid = UUID()
        }
        // The clock is keyed on the SAME classified value: a valid persisted
        // uuid's raw text names the estate's shared clock; an absent value
        // gets an unshared clock at node 0 (fresh). A corrupt value already
        // threw above, so it never reaches here.
        switch (identity, hlc) {
        case (.present(_, let rawText), let injected?):
            self.hlc = EstateClock.install(estateText: rawText, generator: injected)
            return
        case (.present(_, let rawText), nil):
            self.hlc = EstateClock.shared(estateText: rawText)
        case (.absent, let injected?):
            self.hlc = EstateClock(generator: injected)
            return
        case (.absent, nil):
            self.hlc = EstateClock(generator: HLCGenerator(nodeID: 0))
        }
        // Top mode: seed the clock with the caller's `now`. Without a seed,
        // a restart starts the clock at physical time 0 and the next stamp
        // could sort at or before audit events committed before the
        // restart. The seed only advances the clock (a stamp takes the max
        // of the clock and `now`), so the next stamp is strictly after the
        // committed ones only when `now` is not behind them. A refused seed
        // fails the open.
        _ = try self.hlc.stamp(now: EpochMillis.from(now))
    }
}
