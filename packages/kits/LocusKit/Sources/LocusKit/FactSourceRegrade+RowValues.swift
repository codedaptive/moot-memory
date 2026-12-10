import Foundation
import os
import PersistenceKit
import SubstrateKernel
import SubstrateLib
import SubstrateTypes

extension FactSourceRegrade {
    /// The estate's manifest `estate_uuid`, parsed, with its raw text (the
    /// estate clock is keyed on the raw text).
    /// A missing or malformed value refuses: a re-grade event must name its estate.
    static func estateIdentity(rows: any RowStore) async throws -> (uuid: UUID, raw: String) {
        let row = try await rows.query(table: "manifest",
            where: .eq(Column(table: "manifest", name: "key"), .text("estate_uuid")),
            orderBy: [], limit: 1, offset: nil).first
        guard case .text(let raw)? = row?["value"], let uuid = UUID(uuidString: raw) else {
            throw LocusKitError.invalidContent("inbound re-grade: the estate has no readable estate_uuid")
        }
        return (uuid, raw)
    }

    static func int64(_ value: TypedValue?) -> Int64 {
        switch value {
        case .bitmap(let v)?, .int(let v)?: return v
        default: return 0
        }
    }

    static func string(_ value: TypedValue?) -> String {
        if case .text(let s)? = value { return s }
        return ""
    }
}
