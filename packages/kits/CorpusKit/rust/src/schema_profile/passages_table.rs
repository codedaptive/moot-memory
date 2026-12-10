// passages_table.rs: `passages_table`, the standalone passage-range table (standalone-passages builds only).

use persistence_kit::{ColumnDeclaration, TableDeclaration};

/// The standalone passage-range table (declared only when passage
/// indexing is enabled). A passage row is a RANGE over canonical text —
/// it holds no verbatim text.
#[cfg(feature = "standalone-passages")]
pub fn passages_table() -> TableDeclaration {
    TableDeclaration::new(
        "corpus_passages",
        vec![
            ColumnDeclaration::text("passage_id"),
            ColumnDeclaration::text("content_id"),
            ColumnDeclaration::int("revision"),
            ColumnDeclaration::text("digest"),
            ColumnDeclaration::int("utf8_start"),
            ColumnDeclaration::int("utf8_length"),
            ColumnDeclaration::text("policy_fingerprint"),
        ],
        vec!["passage_id".to_string()],
    )
}
