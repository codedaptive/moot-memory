use super::*;

/// TEXT read-back tolerant of `Text`/`Uuid` (SQLite stores UUIDs as
/// TEXT; InMemory round-trips the typed value).
pub(super) fn text_value(row: &StorageRow, name: &str) -> String {
    match row.get(name) {
        Some(TypedValue::Text(s)) => s.clone(),
        Some(TypedValue::Uuid(u)) => u.to_string(),
        _ => String::new(),
    }
}
