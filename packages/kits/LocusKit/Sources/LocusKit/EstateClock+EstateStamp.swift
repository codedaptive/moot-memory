// EstateClock+EstateStamp.swift
//
// The draw of an audit stamp written outside `DrawerStore`: the seam's
// re-grades and ledgered erases, and the upgrade backfills.

import Foundation
import SubstrateTypes

extension EstateClock {

    /// One stamp at `now` from the estate's clock (`shared(estateText:)`), the
    /// one its `DrawerStore` stamps from, for the estate whose raw manifest
    /// `estate_uuid` text is `estateText`.
    ///
    /// - Throws: `InboundSyncStorage.clockRefusal()`'s constraint violation
    ///   when the clock's counter is exhausted; the clock is then unchanged,
    ///   and the caller's transaction rolls back.
    static func estateStamp(estateText: String, now: Date) throws -> HLC {
        do {
            return try shared(estateText: estateText).stamp(now: EpochMillis.from(now))
        } catch LocusKitError.hlcCounterExhausted {
            throw InboundSyncStorage.clockRefusal()
        }
    }
}
