use super::*;

/// Snapshot attestations table.
/// Must stay identical to the other port's declaration.
pub(super) fn snapshot_attestations_table() -> TableDeclaration {
    TableDeclaration {
        name: "snapshot_attestations".to_string(),
        columns: vec![
            ColumnDeclaration::text("snapshot_id"),
            ColumnDeclaration::text("subject_kind"),
            ColumnDeclaration::text("subject_id"),
            ColumnDeclaration::text("merkle_root"),
            ColumnDeclaration::int("key_version").nullable(),
        ],
        primary_key: vec![
            "snapshot_id".to_string(),
            "subject_kind".to_string(),
            "subject_id".to_string(),
        ],
        unique_constraints: Vec::new(),
        generated_columns: Vec::new(),
        append_only: false,
        hashable: false,
    }
}
