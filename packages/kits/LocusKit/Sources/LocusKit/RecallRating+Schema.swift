import Foundation
import PersistenceKit

public extension RecallRating {
    /// The rating ledger's table name.
    static let tableName = "recall_ratings"

    /// The rating ledger's schema, declared through PersistenceKit's schema
    /// ladder so the DDL is identical on every backend. This is the one
    /// declaration of `recall_ratings` in this module: `DrawerStore` applies
    /// it on first use (a fresh estate is stamped at the current format without
    /// running the migration capsules, so no capsule ever creates the table
    /// there) and the 1.8 → 1.9 estate-format capsule applies the same value on
    /// populated estates. Same kit id, version and column set on both paths, so
    /// `migrate(to:)` is a no-op once either has created the table.
    static let schema = SchemaDeclaration(
        kitID: "GLKRecallRatings",
        version: 1,
        tables: [
            TableDeclaration(
                name: tableName,
                columns: [
                    .text("drawer_id", nullable: false),
                    .float("rating", nullable: false),
                    .int("contests", nullable: false),
                    .timestamp("updated_at", nullable: false),
                ],
                primaryKey: ["drawer_id"]
            )
        ]
    )
}
