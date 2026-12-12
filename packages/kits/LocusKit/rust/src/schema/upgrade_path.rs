use super::*;

/// Decide the upgrade path for `stored_version`. Read the ledger raw and
/// call this BEFORE `Storage::open` so the refusal names the version and
/// the remedy. The runner refuses on its own when the stored version sits
/// inside the ladder's range with no hop starting at it (a ladder hole), so
/// no other opener can stamp such an estate current either.
/// Must stay identical to the other port's declaration.
pub fn upgrade_path(stored_version: i32) -> SchemaUpgradePath {
    match stored_version {
        0 => SchemaUpgradePath::Fresh,
        SUPPORTED_UPGRADE_FLOOR | 19 | 20 | 21 | 22 | 23 | 24 => SchemaUpgradePath::Upgrade { from: stored_version },
        SCHEMA_VERSION => SchemaUpgradePath::Current,
        other => SchemaUpgradePath::Unsupported { found: other },
    }
}
