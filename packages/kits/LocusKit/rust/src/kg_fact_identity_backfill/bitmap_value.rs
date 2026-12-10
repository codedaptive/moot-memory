use super::*;

/// Bitmap read-back tolerant of `Bitmap`/`Int` (SQLite reads integers
/// back as `Int`; InMemory preserves `Bitmap`).
pub(super) fn bitmap_value(row: &StorageRow, name: &str) -> i64 {
    match row.get(name) {
        Some(TypedValue::Bitmap(i)) | Some(TypedValue::Int(i)) => *i,
        _ => 0,
    }
}
