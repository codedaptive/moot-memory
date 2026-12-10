use super::*;

pub(crate) fn text(value: Option<&TypedValue>) -> String {
    match value {
        Some(TypedValue::Text(s)) => s.clone(),
        _ => String::new(),
    }
}
