use persistence_kit::types::StorageRow;

use super::{storage_id_text, text_id_spellings};

/// Select one physical row in shared spelling priority: exact, uppercase,
/// lowercase. Native UUID values compare as storage's canonical uppercase text;
/// the selected row is returned unchanged. Callers must fetch every candidate
/// before choosing, not LIMIT 1.
pub(crate) fn preferred_row<'a>(rows: &'a [StorageRow], field: &str, text: &str) -> Option<&'a StorageRow> {
    text_id_spellings(text).iter().find_map(|spelling| rows.iter().find(|row| {
        storage_id_text(row.get(field)).is_some_and(|stored| stored == *spelling)
    }))
}
