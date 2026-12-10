//! T1 of the shared-rows-retained partial index: the declaration's layout
//! signature, with no estate file. The on-disk cases T2..T6 are in the integration
//! program (`tests/integration/shared_rows_retained_index_tests.rs`); the shared
//! constants and the index's description are in `tests/shared_rows_retained_index/mod.rs`.

use corpus_kit::CorpusIndexStateStore;
use persistence_kit::layout_signature_text;

use crate::shared_rows_retained_index::SIGNATURE_LINE;

/// T1. The layout signature of the declaration names the partial index with
/// its exact predicate. The signature is the cross-port parity surface, so the
/// line is matched whole, not as a substring. The kit version is pinned at 4
/// in the same test because the contract forbids a bump for this index.
#[test]
fn layout_signature_declares_shared_rows_retained_partial_index() {
    let decl = CorpusIndexStateStore::schema_declaration();
    assert_eq!(decl.version, 4, "kit schema version must stay 4");
    let text = layout_signature_text(&decl);
    assert!(
        text.lines().any(|line| line == SIGNATURE_LINE),
        "layout signature has no line {SIGNATURE_LINE:?}; got:\n{text}"
    );
}
