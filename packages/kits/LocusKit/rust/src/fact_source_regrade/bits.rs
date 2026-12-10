use super::*;

pub(crate) fn bits(value: Option<&TypedValue>) -> i64 {
    match value {
        Some(TypedValue::Bitmap(v)) | Some(TypedValue::Int(v)) => *v,
        _ => 0,
    }
}
