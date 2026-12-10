// Past 150 lines: the five batch and caller-transaction cases of the inverted index store: one commit per batch, failure isolation and rollback.
use super::*;

// MARK: — Batches: one commit, per-record failure isolation

/// `index_batch` writes N records in ONE transaction of the store's own; each
/// `index` call outside a batch commits on its own. A record that fails rolls
/// the transaction back, is set aside, and the rest commit together: the
/// records on either side stay indexed and the failing one leaves no rows.
#[test]
fn index_batch_is_one_commit_and_a_failing_record_is_left_out_alone() {
    let estate = TempEstate::new("batch");
    let store = InvertedIndexStore::open_for_storage(&estate.storage()).expect("open store");
    let tokens = |word: &str| vec![word.to_string(), "shared".to_string()];

    // Single calls: one durable commit per record.
    store.index("solo-a", &tokens("alpha")).expect("index solo-a");
    store.index("solo-b", &tokens("beta")).expect("index solo-b");
    assert_eq!(store.durable_commit_count(), 2);

    // A trigger makes the record named "bad" fail on its doc-length insert,
    // after its term rows were already written inside the transaction.
    let other = persistence_kit::sqlite_open_v2(estate.path(), rusqlite::OpenFlags::default())
        .expect("sqlite initialisation refused")
        .expect("open second connection");
    other
        .execute_batch(
            "CREATE TRIGGER iix_bad BEFORE INSERT ON iix_doclens WHEN NEW.item_id = 'bad' \
             BEGIN SELECT RAISE(ABORT, 'injected failure'); END;",
        )
        .expect("create trigger");

    let before = store.durable_commit_count();
    let (one, two, three) = (tokens("one"), tokens("two"), tokens("three"));
    let failed = store
        .index_batch(&[("good-1", one.as_slice()), ("bad", two.as_slice()), ("good-2", three.as_slice())])
        .expect("batch commits");
    assert_eq!(failed, vec!["bad".to_string()]);
    assert_eq!(
        store.durable_commit_count() - before,
        1,
        "three records in a batch are one durable commit"
    );

    let count = |item: &str| -> i64 {
        other
            .query_row(
                "SELECT COUNT(*) FROM iix_termfreqs WHERE item_id = ?1",
                [item],
                |row| row.get(0),
            )
            .expect("count")
    };
    assert_eq!(count("good-1"), 2);
    assert_eq!(count("good-2"), 2);
    assert_eq!(count("bad"), 0, "the failing record leaves no term rows behind");
}

/// `index_into` joins the caller's transaction: its postings commit or roll
/// back with it, and the store counts no commit of its own.
#[test]
fn index_into_commits_and_rolls_back_with_the_callers_transaction() {
    let estate = TempEstate::new("into");
    let storage = estate.storage();
    let store = InvertedIndexStore::open_for_storage(&storage).expect("open store");
    let words = vec!["joined".to_string(), "transaction".to_string()];

    storage
        .transaction(IsolationLevel::Serializable, &mut |txn| {
            store.index_into("kept", &words, txn.row_store().as_ref())
        })
        .expect("commit");
    let rolled_back = storage.transaction(IsolationLevel::Serializable, &mut |txn| {
        store.index_into("dropped", &words, txn.row_store().as_ref())?;
        Err(persistence_kit::StorageError::BackendError { underlying: "caller aborts".into() })
    });
    assert!(rolled_back.is_err());

    assert_eq!(store.durable_commit_count(), 0, "the caller's transaction is not the store's commit");
    let hits = store.top_k(&words, 5, BM25Parameters::default(), Algorithm::Wand).expect("keyword recall");
    let ids: Vec<&str> = hits.iter().map(|h| h.item_id.as_str()).collect();
    assert_eq!(ids, vec!["kept"], "only the committed record is indexed");
}

/// The index is rebuilt from the tables in keyset pages; a table larger than
/// one page loads whole. Builds a corpus past the page size and samples
/// document reachability across the full range.
#[test]
fn a_term_table_larger_than_one_load_page_loads_whole() {
    let estate = TempEstate::new("pages");
    let storage = estate.storage();
    let store = InvertedIndexStore::open_for_storage(&storage).expect("open store");
    // 50,001 documents cross LOAD_PAGE_ROWS = 50_000 in the document-length
    // table; two terms each also force 100,002 term rows onto a third page.
    let docs: Vec<(String, Vec<String>)> = (0..50_001)
        .map(|n| (format!("doc-{n:05}"), vec!["common".to_string(), format!("unique{n}")]))
        .collect();
    storage
        .transaction(IsolationLevel::Serializable, &mut |txn| {
            let rows = txn.row_store();
            for (id, words) in &docs {
                store.index_into(id, words, rows.as_ref())?;
            }
            Ok(())
        })
        .expect("index corpus");
    assert_eq!(store.document_count().expect("document count"), 50_001);
    // The 50,001 "common" rows fill the first term page and start the second;
    // unique terms span the second and third. Probe the last document and
    // "unique9999", the last lexical term key, to check the tail of both tables.
    // (The shared term itself scores nothing: every document contains it.)
    let probes = (0..50_001).step_by(997).chain([50_000, 9_999]);
    for n in probes {
        let hits = store.top_k(&[format!("unique{n}")], 1, BM25Parameters::default(), Algorithm::Wand).expect("keyword recall");
        assert_eq!(hits.len(), 1, "doc {n} must load");
        assert_eq!(hits[0].item_id, format!("doc-{n:05}"));
    }
}

/// A fault of the storage, not of a document, fails the first write of every
/// pass: `index_batch` returns it as the error instead of setting every
/// document aside one pass at a time.
#[test]
fn index_batch_returns_a_storage_fault_instead_of_blaming_documents() {
    let estate = TempEstate::new("fault");
    let store = InvertedIndexStore::open_for_storage(&estate.storage()).expect("open store");
    // Every doc-length insert fails, whichever document writes it.
    let other = persistence_kit::sqlite_open_v2(estate.path(), rusqlite::OpenFlags::default())
        .expect("sqlite initialisation refused")
        .expect("open second connection");
    other
        .execute_batch(
            "CREATE TRIGGER iix_all BEFORE INSERT ON iix_doclens \
             BEGIN SELECT RAISE(ABORT, 'storage fault'); END;",
        )
        .expect("create trigger");
    let words = vec!["any".to_string()];
    let items: Vec<(String, Vec<String>)> = (0..20).map(|n| (format!("doc-{n}"), words.clone())).collect();
    let refs: Vec<(&str, &[String])> = items.iter().map(|(id, w)| (id.as_str(), w.as_slice())).collect();
    let outcome = store.index_batch(&refs);
    assert!(outcome.is_err(), "a storage fault is an error, not 20 failed documents: {outcome:?}");
    assert_eq!(store.durable_commit_count(), 0);
}

/// A query that builds the index while a caller's transaction holds new
/// postings reads them mid-transaction; once that transaction rolls back and
/// the caller invalidates, the next query no longer serves them.
#[test]
fn an_index_built_during_a_rolled_back_transaction_is_not_served_after_it() {
    let estate = TempEstate::new("rollback-cache");
    let storage = estate.storage();
    let store = InvertedIndexStore::open_for_storage(&storage).expect("open store");
    store.index("kept", &tokens(&["stable", "words"])).expect("index kept");
    let words = tokens(&["phantom", "words"]);
    let rolled_back = storage.transaction(IsolationLevel::Serializable, &mut |txn| {
        store.index_into("phantom-doc", &words, txn.row_store().as_ref())?;
        // A query mid-transaction builds and caches the index.
        let seen = store.top_k(&tokens(&["phantom"]), 5, BM25Parameters::default(), Algorithm::Wand).expect("keyword recall");
        assert_eq!(seen.len(), 1, "the open transaction's row is visible on the one connection");
        Err(persistence_kit::StorageError::BackendError { underlying: "caller aborts".into() })
    });
    assert!(rolled_back.is_err());
    store.invalidate();
    let after = store.top_k(&tokens(&["phantom"]), 5, BM25Parameters::default(), Algorithm::Wand).expect("keyword recall");
    assert!(after.is_empty(), "the rolled-back posting must not be served: {after:?}");
    let kept = store.top_k(&tokens(&["stable"]), 5, BM25Parameters::default(), Algorithm::Wand).expect("keyword recall");
    assert_eq!(kept.len(), 1);
}
