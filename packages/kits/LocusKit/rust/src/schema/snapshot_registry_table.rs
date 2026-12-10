use super::*;

// ---------------------------------------------------------------------------
// snapshot_registry + snapshot_attestations (NT-L3 Part 3)
// ---------------------------------------------------------------------------

/// Snapshot registry table.
/// Must stay identical to the other port's declaration.
pub(super) fn snapshot_registry_table() -> TableDeclaration {
    TableDeclaration {
        name: "snapshot_registry".to_string(),
        columns: vec![
            ColumnDeclaration::text("snapshot_id"),
            ColumnDeclaration::hlc("hlc"),
            ColumnDeclaration::text("label").nullable(),
            ColumnDeclaration::timestamp("created_at"),
        ],
        primary_key: vec!["snapshot_id".to_string()],
        unique_constraints: Vec::new(),
        generated_columns: Vec::new(),
        append_only: false,
        hashable: false,
    }
}
