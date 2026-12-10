//! `MODEL_VERSION`.

/// Pinned HF revision of sentence-transformers/all-MiniLM-L6-v2.
/// Changing this constant invalidates all stored vectors and requires a
/// re-index; bump the golden-pin test when upgrading.
pub const MODEL_VERSION: &str = "1110a243fdf4706b3f48f1d95db1a4f5529b4d41";
