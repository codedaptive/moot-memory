// DrawerStore+getDrawer.swift
//
// `getDrawer`: Look up a drawer through the shared spellings.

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
    /// Look up a drawer through the shared spellings. Returns its stored id,
    /// preferring exact caller text, then uppercase UUID, then lowercase UUID;
    /// returns nil on miss.
    public func getDrawer(id: String) async throws -> Drawer? {
        let row = try await LocusID.preferredRow(table: "drawers", id: id, rows: storage.rowStore)
        guard let row else { return nil }
        let drawers = try decodeDrawerRows([row])
        return drawers.first
    }
}
