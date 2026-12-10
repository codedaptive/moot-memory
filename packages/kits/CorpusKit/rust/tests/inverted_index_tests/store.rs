// Past 150 lines: the InvertedIndexStore lifecycle cases (index, remove, re-index, close and reopen, delete rollback) over the same two index tables.
use super::*;

/// INTERFACE:3952-3953, :3973; Swift removeDeletesInOneTransaction and deleteAllDeletesInOneTransaction.
#[test]
fn failed_deletes_roll_back_both_index_tables() {
    let estate = TempEstate::new("delete-rollback");
    let storage = estate.storage();
    let store = InvertedIndexStore::open_for_storage(&storage).unwrap();
    store.index("doc-1", &tokens(DOC1_V1)).unwrap();
    store.index("doc-2", &tokens(DOC2)).unwrap();
    let terms = termfreq_rows(&storage);
    let lengths = doclen_rows(&storage);
    assert_eq!(terms, expected_v1_termfreqs());
    assert_eq!(lengths, dl_rows(&[("doc-1", 4), ("doc-2", 2)]));
    let connection = persistence_kit::sqlite_open_v2(estate.path(), rusqlite::OpenFlags::default())
        .unwrap().unwrap();
    connection.execute_batch(
        "CREATE TRIGGER refuse_doclen_delete BEFORE DELETE ON iix_doclens \
         BEGIN SELECT RAISE(ABORT, 'injected delete failure'); END;"
    ).unwrap();
    assert!(store.remove("doc-1").is_err());
    assert_eq!(termfreq_rows(&storage), terms);
    assert_eq!(doclen_rows(&storage), lengths);
    assert!(store.clear_all().is_err());
    assert_eq!(termfreq_rows(&storage), terms);
    assert_eq!(doclen_rows(&storage), lengths);
}

#[test]
fn store_index_and_query() {
    let (store, _estate) = open_sqlite_store();

    store.index("item-1", &tokens(&["cat", "cat", "dog"])).unwrap();
    store.index("item-2", &tokens(&["cat", "bird"])).unwrap();
    store.index("item-3", &tokens(&["dog", "dog", "dog", "bird"])).unwrap();

    let hits = store.top_k(&tokens(&["cat", "dog"]), 2, BM25Parameters::default(), Algorithm::BlockMaxWand).expect("keyword recall");

    assert_eq!(hits.len(), 2, "should return 2 hits");
    // item-1 has both cat(×2)+dog(×1) → ranks first.
    assert_eq!(hits[0].item_id, "item-1", "item-1 (cat+dog) must rank first");
    assert!(hits[0].impact > 0.0, "score must be positive");
}

#[test]
fn store_remove_drops_doc() {
    let (store, _estate) = open_sqlite_store();

    store.index("ephemeral", &tokens(&["unique", "rare", "keyword"])).unwrap();
    assert_eq!(store.document_count().expect("document count"), 1);

    let before = store.top_k(&tokens(&["unique"]), 5, BM25Parameters::default(), Algorithm::Wand).expect("keyword recall");
    assert!(!before.is_empty(), "should find doc before removal");

    store.remove("ephemeral").unwrap();
    assert_eq!(store.document_count().expect("document count"), 0);

    let after = store.top_k(&tokens(&["unique"]), 5, BM25Parameters::default(), Algorithm::Wand).expect("keyword recall");
    assert!(after.is_empty(), "should not find removed doc");
}

#[test]
fn store_reindex_replaces_content() {
    let (store, _estate) = open_sqlite_store();

    store.index("mutable", &tokens(&["original", "content"])).unwrap();
    let before = store.top_k(&tokens(&["original"]), 5, BM25Parameters::default(), Algorithm::Wand).expect("keyword recall");
    assert!(!before.is_empty(), "original must be findable");

    store.index("mutable", &tokens(&["completely", "different", "text"])).unwrap();

    let after_old = store.top_k(&tokens(&["original"]), 5, BM25Parameters::default(), Algorithm::Wand).expect("keyword recall");
    assert!(after_old.is_empty(), "original must be gone after re-index");

    let after_new = store.top_k(&tokens(&["different"]), 5, BM25Parameters::default(), Algorithm::Wand).expect("keyword recall");
    assert!(!after_new.is_empty(), "new term must be findable after re-index");

    assert_eq!(store.document_count().expect("document count"), 1, "doc count must stay 1 after re-index");
}

// MARK: — Re-index replaces rows: whole-table characterization, both backends
//
// `index_into` deletes an item's rows, then plain-inserts one row per
// distinct term and one length row. These tests read the WHOLE iix_termfreqs
// and iix_doclens tables through the storage row store after each step and
// compare them to the exact expected rows, on InMemory and on SQLite, so a
// re-index that left an old term row behind, kept a stale frequency or
// length, or collided with its own earlier insert inside one transaction
// fails here on either backend.

/// Index, re-index with a different term set, then re-index empty: after
/// each step the whole of both tables equals the expected rows exactly.
#[test]
fn store_reindex_replaces_every_row_on_each_backend() {
    for (backend, storage, _estate) in replace_backends() {
        let store = InvertedIndexStore::open_for_storage(&storage).expect("open store");

        store.index("doc-1", &tokens(DOC1_V1)).unwrap();
        store.index("doc-2", &tokens(DOC2)).unwrap();
        assert_eq!(termfreq_rows(&storage), expected_v1_termfreqs(), "{backend}: first index termfreqs");
        assert_eq!(doclen_rows(&storage), dl_rows(&[("doc-1", 4), ("doc-2", 2)]), "{backend}: first index doclens");

        store.index("doc-1", &tokens(DOC1_V2)).unwrap();
        assert_eq!(termfreq_rows(&storage), expected_v2_termfreqs(), "{backend}: re-index termfreqs");
        assert_eq!(doclen_rows(&storage), dl_rows(&[("doc-1", 5), ("doc-2", 2)]), "{backend}: re-index doclens");
        let gamma = store.top_k(&tokens(&["gamma"]), 5, BM25Parameters::default(), Algorithm::Wand).expect("keyword recall");
        let ids: Vec<&str> = gamma.iter().map(|h| h.item_id.as_str()).collect();
        assert_eq!(ids, vec!["doc-2"], "{backend}: doc-1 dropped gamma on re-index");

        store.index("doc-1", &[]).unwrap();
        assert_eq!(
            termfreq_rows(&storage),
            tf_rows(&[("beta", "doc-2", 1), ("gamma", "doc-2", 1)]),
            "{backend}: empty re-index leaves doc-1 no term rows"
        );
        assert_eq!(doclen_rows(&storage), dl_rows(&[("doc-2", 2)]), "{backend}: empty re-index leaves doc-1 no length row");
    }
}

/// The same item indexed twice inside ONE caller transaction: the second
/// `index_into` deletes the first's uncommitted rows, so its plain inserts do
/// not collide and the committed rows are the second version's.
#[test]
fn index_into_twice_in_one_transaction_keeps_the_second_version() {
    for (backend, storage, _estate) in replace_backends() {
        let store = InvertedIndexStore::open_for_storage(&storage).expect("open store");
        store.index("doc-2", &tokens(DOC2)).unwrap();
        let (v1, v2) = (tokens(DOC1_V1), tokens(DOC1_V2));
        storage
            .transaction(IsolationLevel::Serializable, &mut |txn| {
                let rows = txn.row_store();
                store.index_into("doc-1", &v1, rows.as_ref())?;
                store.index_into("doc-1", &v2, rows.as_ref())
            })
            .unwrap_or_else(|e| panic!("{backend}: one transaction, two versions: {e:?}"));
        assert_eq!(termfreq_rows(&storage), expected_v2_termfreqs(), "{backend}: termfreqs");
        assert_eq!(doclen_rows(&storage), dl_rows(&[("doc-1", 5), ("doc-2", 2)]), "{backend}: doclens");
    }
}

/// A batch that lists the same item twice commits the later version and
/// sets no document aside.
#[test]
fn index_batch_with_a_repeated_item_keeps_the_later_version() {
    for (backend, storage, _estate) in replace_backends() {
        let store = InvertedIndexStore::open_for_storage(&storage).expect("open store");
        let (v1, v2, d2) = (tokens(DOC1_V1), tokens(DOC1_V2), tokens(DOC2));
        let failed = store
            .index_batch(&[("doc-1", v1.as_slice()), ("doc-2", d2.as_slice()), ("doc-1", v2.as_slice())])
            .unwrap_or_else(|e| panic!("{backend}: batch commits: {e:?}"));
        assert!(failed.is_empty(), "{backend}: no document set aside, got {failed:?}");
        assert_eq!(termfreq_rows(&storage), expected_v2_termfreqs(), "{backend}: termfreqs");
        assert_eq!(doclen_rows(&storage), dl_rows(&[("doc-1", 5), ("doc-2", 2)]), "{backend}: doclens");
    }
}

#[test]
fn store_close_reopen_retains_state() {
    // One estate file, reopened across two store sessions.
    let estate = TempEstate::new("roundtrip");

    // Session 1: index two documents.
    {
        let store = InvertedIndexStore::open_for_storage(&estate.storage()).expect("open store");
        store.index("persistent-1", &tokens(&["persistent", "data", "storage"])).unwrap();
        store.index("persistent-2", &tokens(&["data", "analysis", "machine"])).unwrap();
    }

    // Session 2: reopen and verify state persisted.
    {
        let store = InvertedIndexStore::open_for_storage(&estate.storage()).expect("reopen store");
        assert_eq!(store.document_count().expect("document count"), 2, "state must persist across reopen");
        let hits = store.top_k(&tokens(&["data"]), 5, BM25Parameters::default(), Algorithm::Wand).expect("keyword recall");
        assert!(!hits.is_empty(), "persisted index must answer queries after reopen");
    }
}
