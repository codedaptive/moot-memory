// Past 150 lines: one case, Test A, whose steps (v3 rows, v4 reopen, the upgrade ops, then the checks) run in order on one estate.
use super::*;

// ─── Test A ──────────────────────────────────────────────────────────────────

/// Test A — migration is CREATE-only; upgrade ops clear legacy rows,
/// preserve growth anchors, and set the reindex latch.
///
/// Steps:
///   1. Open v3 estate. Write 3 legacy vocab rows + one counts row
///      (doc_count=42, vocab_size=17, counts=b"legacy").
///   2. Close; re-open with v4 schema. Migration runs (CREATE-only).
///   3. Assert vocab rows are STILL PRESENT immediately after migration —
///      the open path does NOT bulk-transform.
///   4. Apply upgrade ops:
///      a. DELETE all rows from corpus_provider_vocab.
///      b. UPDATE corpus_provider_counts SET counts = b"".
///      c. Call reindex_required() (reindex latch).
///   5. Assert:
///      - vocab table: empty.
///      - v4 term payloads: empty (upgrade did not write any).
///      - growth anchors (doc_count=42, vocab_size=17): preserved.
///      - manifest latch "corpus_reindex_required": "1".
#[test]
fn migration_clears_vocab_preserves_anchors_and_sets_latch() {
    let (path, _scratch) = scratch_path();

    // ── Step 1: open v3, write legacy data ───────────────────────────────────
    {
        let st = open_storage(&path);
        st.migrate(&v3_schema()).expect("v3 migrate");

        let rs = st.row_store();

        // Three legacy vocab rows for model "random-indexing-v1" / "1.0.0".
        for (i, term) in ["alpha", "beta", "gamma"].iter().enumerate() {
            let mut values: BTreeMap<String, TypedValue> = BTreeMap::new();
            values.insert("model_id".into(), TypedValue::Text("random-indexing-v1".into()));
            values.insert("model_version".into(), TypedValue::Text("1.0.0".into()));
            values.insert("term".into(), TypedValue::Text(term.to_string()));
            values.insert("vector".into(), TypedValue::Blob(term_vector(i as u8)));
            rs.upsert(
                "corpus_provider_vocab",
                values,
                &["model_id".into(), "model_version".into(), "term".into()],
            )
            .expect("insert vocab row");
        }

        // One counts row: opaque blob + anchors.
        let mut values: BTreeMap<String, TypedValue> = BTreeMap::new();
        values.insert("model_id".into(), TypedValue::Text("random-indexing-v1".into()));
        values.insert("model_version".into(), TypedValue::Text("1.0.0".into()));
        values.insert("counts".into(), TypedValue::Blob(b"legacy".to_vec()));
        values.insert("doc_count".into(), TypedValue::Int(42));
        values.insert("vocab_size".into(), TypedValue::Int(17));
        values.insert("updated_at".into(), TypedValue::Timestamp(NOW_MILLIS));
        rs.upsert(
            "corpus_provider_counts",
            values,
            &["model_id".into(), "model_version".into()],
        )
        .expect("insert counts row");

        let _ = st.close();
    }

    // ── Step 2: re-open with v4 schema — migration runs ──────────────────────
    let st = open_storage(&path);
    // The v4 schema carries the v3→v4 migration (CREATE corpus_provider_term_dictionary
    // + corpus_provider_term_payload). PersistenceKit detects the recorded version (3)
    // and applies the migration — a CREATE-only step.
    st.migrate(&CorpusProviderCountsStore::schema_declaration())
        .expect("v4 migrate");

    // ── Step 3: vocab rows must still be present ───────────
    let vocab_rows_after_migration = st
        .row_store()
        .query("corpus_provider_vocab", None, &[], None, None)
        .expect("query vocab after migration");
    assert_eq!(
        vocab_rows_after_migration.len(),
        3,
        "v3→v4 migration is CREATE-only: legacy vocab rows must be present immediately \
         after migration (bulk transform belongs in mootx01 upgrade, not the open path — ee#49)"
    );

    // ── Step 4: apply upgrade ops ─────────────────────────────────────────────

    let rs = st.row_store();

    // 4a. DELETE all rows from corpus_provider_vocab.
    let vocab_deleted = rs
        .delete("corpus_provider_vocab", &StoragePredicate::IsTrue)
        .expect("delete vocab");
    assert_eq!(
        vocab_deleted, 3,
        "DELETE must clear all 3 legacy vocab rows"
    );

    // 4b. UPDATE corpus_provider_counts SET counts = b"" (zero the stale blob).
    let mut zero: BTreeMap<String, TypedValue> = BTreeMap::new();
    zero.insert("counts".into(), TypedValue::Blob(vec![]));
    let counts_updated = rs
        .update("corpus_provider_counts", zero, &StoragePredicate::IsTrue)
        .expect("zero counts blob");
    assert_eq!(
        counts_updated, 1,
        "UPDATE must touch exactly the one counts row"
    );

    // 4c. Call the reindex latch. In-memory queue — the latch enqueues a marker
    //     and writes to the manifest table. If the enqueue fails (never here),
    //     the manifest key is left clear and the deferral message is printed.
    let queue = in_memory_queue();
    // The latch reads and writes `manifest` through `st`, a new instance, so the
    // manifest declaration is registered on it first (the caller precondition).
    st.migrate(&manifest_schema()).expect("manifest migrate");
    reindex_required(&queue, st.as_ref(), NOW_MILLIS)
        .expect("reindex_required must not fail");

    // ── Step 5: assert final state ────────────────────────────────────────────

    // 5a. Vocab table must be empty.
    let vocab_after = rs
        .query("corpus_provider_vocab", None, &[], None, None)
        .expect("query vocab after upgrade");
    assert!(
        vocab_after.is_empty(),
        "vocab table must be empty after upgrade ops; found {} rows",
        vocab_after.len()
    );

    // 5b. V4 term payloads must be empty (upgrade does not write any).
    let store = CorpusProviderCountsStore::new(st.clone());
    let v4_terms = store.load_term_payloads("random-indexing-v1")
        .expect("load_term_payloads");
    assert!(
        v4_terms.is_empty(),
        "no v4 term payloads must exist after upgrade (they are written by the next reindex, \
         not by the migration or upgrade step)"
    );

    // 5c. Growth anchors must be preserved (UPDATE touched only the counts column).
    let anchor = store
        .growth_anchor("random-indexing-v1", "1.0.0")
        .expect("growth_anchor")
        .expect("counts row must still exist after upgrade");
    assert_eq!(
        anchor.document_count, 42,
        "doc_count anchor must survive counts blob zero"
    );
    assert_eq!(
        anchor.vocab_size, 17,
        "vocab_size anchor must survive counts blob zero"
    );

    // 5d. Reindex manifest latch must be "1".
    let flag = read_manifest_flag(st.as_ref());
    assert_eq!(
        flag.as_deref(),
        Some("1"),
        "reindex manifest key must be '1' after reindex_required; got {:?}",
        flag
    );

    let _ = st.close();
}
