// KGFactIdentityBackfill.swift
//
// One-shot, re-runnable backfill that moves `kg_facts.sourceDrawerID` values
// written before the identity columns existed into the column each value
// actually belongs in (`addedBy`, `foreignSourceKey`, `foreignRecordID`).
// Those estates parked three kinds of non-drawer identity in
// `sourceDrawerID`: the MCP host identity, the foreign palace's stable source
// key, and the imported triple's own id. New writes land in the right
// columns. This backfill converges the older rows.
//
// Run ONLY by `mootx01 upgrade` — Bob's ruling makes upgrade the sole
// migration vehicle: no detection or prompting lives anywhere else (not
// serve, not install, not the App, not an MCP tool).
//
// Design invariant, inherited from EstateEncryptionMigrator:
//
//   EVERY FAILURE PATH LEAVES A WORKING ESTATE AT THE CANONICAL PATH.
//
// Met here without the clone → verify → swap shape, because a column
// backfill has no half-written-file hazard: every move is one per-row
// UPDATE that sets the target column and clears `sourceDrawerID`
// together, so each row is always in exactly one of two readable shapes
// (pre-move or post-move) and the palace dedup anchor serves both (its
// legacy fallback reads `sourceDrawerID` when the new columns are
// empty). A crash mid-run is completed by the next run; a second run
// over a migrated estate changes nothing because migrated rows leave
// the scan set (`sourceDrawerID` is empty), and class-A inheritance only
// fires on the all-zero bitmap shape that rows written before the identity
// columns carry.
//
// Classification is deterministic, never heuristic: a value moves only
// when EXACTLY ONE of the four evidence rules matches it. Zero matches
// or multiple matches leave the row in place, counted — a misfiled
// identity is worse than an unmigrated one, because the unmigrated one
// is still findable.

import Foundation
import PersistenceKit

/// The backfill. Stateless; all evidence comes from the estate itself
/// plus the injected foreign-key resolver.
public enum KGFactIdentityBackfill {

    /// Every host identity ever compiled into a production
    /// `serverIdentity`/`server_identity`. The set is CLOSED by code
    /// audit, not guessed by string shape:
    ///   - "mootx01"        — Swift `ServeCommand` and every Rust entry
    ///                        point (serve, standalone server, registry default).
    ///   - "aria-mcp-server" — Swift standalone server and the
    ///                        `ToolDispatcher` default parameter.
    ///   - "aria-mcp"        — printed as the Rust standalone server's banner
    ///                        in some builds; estates written by those builds
    ///                        carry it.
    ///   - "Gateway"         — the App's `MootBridge` default
    ///                        `serverName` (`attachInMemory(serverName:)`
    ///                        and the catalog-record attach pass the
    ///                        same value), forwarded verbatim as the
    ///                        host identity for estates served through
    ///                        the App gateway.
    /// A value outside this set is never treated as a host identity.
    public static let knownHostIdentities: Set<String> = [
        "mootx01", "aria-mcp-server", "aria-mcp", "Gateway",
    ]

}
