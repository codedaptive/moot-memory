import Foundation
import SubstrateML
import PersistenceKit

extension LocusKitSchema {
    /// The v23 repair statement, identical on both backends: a NULL event
    /// time becomes the row's creation time. Runs before the rebuild that
    /// makes the column NOT NULL, so no populated estate can fail the hop.
    static let eventTimeRepairSQL =
        "UPDATE \"drawers\" SET \"eventTime\" = \"filedAt\" WHERE \"eventTime\" IS NULL"
}
