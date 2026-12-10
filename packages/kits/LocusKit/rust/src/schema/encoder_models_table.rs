use super::*;

/// The span-encoder registry (Encoder Rerank Program §2): one row per
/// shipped encoder per device, one row active at a time, marked by bit 0
/// of `is_active`. The active row is what the recall stage and the span-encode duty
/// read; `EncoderModelStore` is the only writer (`upsert`, `activate`).
///
/// Column notes. `model_id` is `<model>-w<window_words>`: the span window
/// is part of the identity, so a different window is a different index and
/// is never compared. `model_version` is the weights revision; a weights
/// change is a new version and a re-index. `query_prefix` / `doc_prefix`
/// are "" when the model card has none. `pooling` is "mean" or "cls".
/// `tokenizer_hash` is the sha256 hex of the vendored vocab file, checked at
/// load. `overlap_divisor` 2 = half overlap (step = window / 2). `max_spans`
/// caps the spans per drawer (32). `max_sequence` is the model's token
/// limit. `is_active` is an INTEGER bitmap per house style (no bool fields). `ext` is
/// the fleet forward-compat slot. Must stay identical to the other port's declaration.
pub(super) fn encoder_models_table() -> TableDeclaration {
    TableDeclaration {
        name: "encoder_models".to_string(),
        columns: vec![
            ColumnDeclaration::text("model_id"),
            ColumnDeclaration::text("model_version"),
            ColumnDeclaration::int("dim"),
            ColumnDeclaration::text("query_prefix"),
            ColumnDeclaration::text("doc_prefix"),
            ColumnDeclaration::text("pooling"),
            ColumnDeclaration::text("tokenizer_hash"),
            ColumnDeclaration::int("window_words"),
            ColumnDeclaration::int("overlap_divisor"),
            ColumnDeclaration::int("max_spans"),
            ColumnDeclaration::int("max_sequence"),
            // is_active: bit 0 set = the configured model on this device, clear = shipped
            // but idle. INTEGER per house style; bit 0 decoded by `is_active()`.
            ColumnDeclaration::int("is_active").with_default(TypedValue::Int(0)),
            ColumnDeclaration::json("ext").nullable(),
        ],
        primary_key: vec!["model_id".to_string()],
        unique_constraints: Vec::new(),
        generated_columns: Vec::new(),
        append_only: false,
        // A registry row carries no content to hash; only content tables
        // opt into hash-on-write.
        hashable: false,
    }
}
