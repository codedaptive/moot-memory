// Past 150 lines: Test B, the fresh and migrated v4 estates read alike (one case of about 150 lines over two estates), and delete_all over every layout.
use super::*;

// ─── Test B ──────────────────────────────────────────────────────────────────

/// Test B — fresh v4 estate and migrated v4 estate converge at the read layer.
///
/// Writes identical term payloads to:
///   - a fresh estate opened directly with the v4 schema, and
///   - an estate opened at v3, migrated to v4, and then written with the same data.
///
/// `load_term_payloads` must return the same (term, vector) pairs from both
/// estates, proving the two code paths share one consistent read layer.
#[test]
fn fresh_and_migrated_v4_converge() {
    let (fresh_path, _fresh_scratch) = scratch_path();
    let (migrated_path, _migrated_scratch) = scratch_path();

    // The shared term data: three terms for "random-indexing-v1".
    let terms: Vec<(String, Vec<u8>)> = vec![
        ("delta".to_string(), term_vector(10)),
        ("epsilon".to_string(), term_vector(11)),
        ("zeta".to_string(), term_vector(12)),
    ];

    // ── Fresh v4 estate ───────────────────────────────────────────────────────
    {
        let st = open_storage(&fresh_path);
        st.migrate(&CorpusProviderCountsStore::schema_declaration())
            .expect("fresh v4 migrate");

        let rs = st.row_store();

        // Write a counts header row so the key exists (needed for growth_anchor;
        // not required for load_term_payloads, but mirrors the migration path).
        let mut values: BTreeMap<String, TypedValue> = BTreeMap::new();
        values.insert("model_id".into(), TypedValue::Text("random-indexing-v1".into()));
        values.insert("model_version".into(), TypedValue::Text("1.0.0".into()));
        values.insert("counts".into(), TypedValue::Blob(vec![]));
        values.insert("doc_count".into(), TypedValue::Int(0));
        values.insert("vocab_size".into(), TypedValue::Int(0));
        values.insert("updated_at".into(), TypedValue::Timestamp(NOW_MILLIS));
        rs.upsert(
            "corpus_provider_counts",
            values,
            &["model_id".into(), "model_version".into()],
        )
        .expect("fresh v4: insert counts header");

        // Write term payloads via the v4 path.
        let store = CorpusProviderCountsStore::new(st.clone());
        store
            .replace_term_payloads_into("random-indexing-v1", &terms, &rs)
            .expect("fresh v4: replace_term_payloads_into");

        let _ = st.close();
    }

    // ── Migrated v4 estate ────────────────────────────────────────────────────
    {
        // Open at v3 with a counts row and legacy vocab.
        let st = open_storage(&migrated_path);
        st.migrate(&v3_schema()).expect("migrated: v3 migrate");

        let rs = st.row_store();

        // Write a counts row + legacy vocab (simulates a real pre-migration estate).
        let mut values: BTreeMap<String, TypedValue> = BTreeMap::new();
        values.insert("model_id".into(), TypedValue::Text("random-indexing-v1".into()));
        values.insert("model_version".into(), TypedValue::Text("1.0.0".into()));
        values.insert("counts".into(), TypedValue::Blob(b"old_blob".to_vec()));
        values.insert("doc_count".into(), TypedValue::Int(7));
        values.insert("vocab_size".into(), TypedValue::Int(3));
        values.insert("updated_at".into(), TypedValue::Timestamp(NOW_MILLIS));
        rs.upsert(
            "corpus_provider_counts",
            values,
            &["model_id".into(), "model_version".into()],
        )
        .expect("migrated: insert v3 counts row");

        for (i, term) in terms.iter().enumerate() {
            let mut v: BTreeMap<String, TypedValue> = BTreeMap::new();
            v.insert("model_id".into(), TypedValue::Text("random-indexing-v1".into()));
            v.insert("model_version".into(), TypedValue::Text("1.0.0".into()));
            v.insert("term".into(), TypedValue::Text(term.0.clone()));
            v.insert("vector".into(), TypedValue::Blob(term_vector(i as u8)));
            rs.upsert(
                "corpus_provider_vocab",
                v,
                &["model_id".into(), "model_version".into(), "term".into()],
            )
            .expect("migrated: insert vocab row");
        }

        let _ = st.close();
    }

    // Re-open the migrated estate with the v4 schema — migration runs.
    let st_migrated = open_storage(&migrated_path);
    st_migrated
        .migrate(&CorpusProviderCountsStore::schema_declaration())
        .expect("migrated: v4 migrate");

    // Apply upgrade ops (mirrors steps 1 and 2 of corpus_counts_migration_core in
    // apps/mootx01/rust/src/commands/upgrade.rs).
    {
        let rs = st_migrated.row_store();
        rs.delete("corpus_provider_vocab", &StoragePredicate::IsTrue)
            .expect("migrated: delete vocab");
        let mut zero: BTreeMap<String, TypedValue> = BTreeMap::new();
        zero.insert("counts".into(), TypedValue::Blob(vec![]));
        rs.update("corpus_provider_counts", zero, &StoragePredicate::IsTrue)
            .expect("migrated: zero counts");

        // Write the same v4 term payloads as the fresh estate.
        let store = CorpusProviderCountsStore::new(st_migrated.clone());
        store
            .replace_term_payloads_into("random-indexing-v1", &terms, &rs)
            .expect("migrated: replace_term_payloads_into");
    }

    // ── Read-layer equivalence proof ──────────────────────────────────────────

    // Load from the fresh v4 estate.
    let st_fresh = open_storage(&fresh_path);
    st_fresh
        .migrate(&CorpusProviderCountsStore::schema_declaration())
        .expect("fresh read: migrate");
    let fresh_store = CorpusProviderCountsStore::new(st_fresh.clone());
    let mut fresh_terms = fresh_store
        .load_term_payloads("random-indexing-v1")
        .expect("fresh read: load_term_payloads");

    // Load from the migrated v4 estate.
    let migrated_store = CorpusProviderCountsStore::new(st_migrated.clone());
    let mut migrated_terms = migrated_store
        .load_term_payloads("random-indexing-v1")
        .expect("migrated read: load_term_payloads");

    // Sort both by term for stable comparison (load order is not specified).
    fresh_terms.sort_by(|a, b| a.0.cmp(&b.0));
    migrated_terms.sort_by(|a, b| a.0.cmp(&b.0));

    assert_eq!(
        fresh_terms.len(),
        migrated_terms.len(),
        "fresh v4 and migrated v4 must return the same number of terms \
         (fresh={}, migrated={})",
        fresh_terms.len(),
        migrated_terms.len()
    );
    assert_eq!(
        fresh_terms, migrated_terms,
        "fresh v4 and migrated v4 must return byte-identical term dictionaries — \
         the v4 read path is identical regardless of whether the estate was \
         freshly created or migrated from v3"
    );

    let _ = st_fresh.close();
    let _ = st_migrated.close();
}

/// delete_all must clear EVERY layout: the v3 vocab table and the v4 pair.
#[test]
fn delete_all_clears_every_layout() {
    let (path, _scratch) = scratch_path();
    let storage = open_storage(&path);
    storage.migrate(&CorpusProviderCountsStore::schema_declaration()).unwrap();
    let store = CorpusProviderCountsStore::new(storage.clone());
    let rs = storage.row_store();

    store.upsert(&PersistedCounts {
        model_id: "random-indexing-v1".into(),
        model_version: "1".into(),
        counts: b"blob".to_vec(),
        document_count: 1,
        vocab_size: 1,
        updated_at_millis: 1_700_000_000_000,
    }).unwrap();
    store.replace_vocab_into("random-indexing-v1", "1",
        &[("legacy".to_string(), vec![9u8])], &rs).unwrap();
    store.replace_term_payloads_into("random-indexing-v1",
        &[("modern".to_string(), vec![7u8])], &rs).unwrap();
    // Populated pre-state in BOTH layouts (falsification anchor).
    assert_eq!(store.load_term_payloads("random-indexing-v1").unwrap().len(), 1);
    assert_eq!(store.load_vocab("random-indexing-v1", "1").unwrap().len(), 1);

    store.delete_all().unwrap();

    assert!(store.load_term_payloads("random-indexing-v1").unwrap().is_empty(),
        "v4 payloads must not survive delete_all — stale v4 shadows the restore path");
    assert!(store.load_vocab("random-indexing-v1", "1").unwrap().is_empty(),
        "v3 vocab must not survive delete_all");
    assert_eq!(rs.count("corpus_provider_term_dictionary", None).unwrap(), 0,
        "dictionary rows must not survive delete_all");
}
