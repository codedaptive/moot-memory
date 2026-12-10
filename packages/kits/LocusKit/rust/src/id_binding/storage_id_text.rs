use persistence_kit::types::TypedValue;

use crate::drawer_fingerprint::uuid_text;

/// The TEXT comparison form storage uses for a held id: TEXT bytes unchanged,
/// a native UUID as uppercase hyphenated text. This does not decode or rewrite
/// the stored value; exact writebacks must use this form rather than a model's
/// potentially different UUID rendering.
pub(crate) fn storage_id_text(value: Option<&TypedValue>) -> Option<String> {
    match value {
        Some(TypedValue::Text(text)) => Some(text.clone()),
        Some(TypedValue::Uuid(id)) => Some(uuid_text(id)),
        _ => None,
    }
}
