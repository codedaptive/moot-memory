// BundleStore tests, one subject per child module (declared at the end of this file).
// Past 150 lines: the header and the setup bundle_store_tests's child test modules share; one file keeps the helpers they share.
// Tests for BundleStore (persistence-kit-backed chunks table).
//
// INTELLECTUS LOCK: every test that calls store.insert (which emits
// corpuskit.ingest.* metrics via BundleStore::insert) holds the shared lock
// (tests/serial) for its entire duration, so no exclusive telemetry test
// sees its emissions in a capturing sink. Tests that insert nothing take no
// lock.

use corpus_kit::{BundleStore, Chunk, Corpus, CorpusKitError, CorpusKitSync, CorpusSyncEngineKind, EmbeddingModelConfig};
use convergence_kit::{FederationRelay, FederationSyncEngine, LocalIdentity};
use persistence_kit::{
    inmemory::InMemoryStorage, BackendConfiguration, EstateConfiguration, SqliteStorage, Storage,
    SchemaDeclaration, StorageError, TypedValue,
};
use std::collections::{BTreeMap, HashSet};
use std::path::PathBuf;
use std::sync::Arc;
use substrate_types::merkle_root::MerkleRoot;
// ─────────────────────────────────────────────────────────────────
// DO NOT REIMPLEMENT SUBSTRATE MATH.
//
// The substrate publishes conformance-gated, byte-identical
// Swift+Rust implementations of every primitive listed in
// docs/engineering/HARNESS_REFERENCE.md. If you
// need a SimHash, Hamming distance, OR-reduce, Fingerprint256 op,
// HammingNN top-K, HLC tick, AuditGate admit, MatrixDecay, audit-
// log fold, Bradley-Terry update, NMF, FFT, eigenvalue centrality,
// or any other substrate primitive, it's already in substrate-types,
// substrate-kernel, or substrate-ml. CI catches drift four ways.
// ─────────────────────────────────────────────────────────────────
use substrate_types::hlc::HLC;
use uuid::Uuid;

use crate::serial::shared_lock;

/// The instant every insert in this module's tests files its chunks at. `insert` takes the write's instant
/// and stamps `created_at` with it; no test here reads `created_at` except the one that pins it.
const FILED_MILLIS: i64 = 1_000_000;

fn make_store() -> BundleStore {
    let storage: Arc<dyn Storage> = Arc::new(InMemoryStorage::with_estate(Uuid::new_v4()));
    BundleStore::open(storage).expect("open bundle store")
}

/// A fresh scratch directory under the system temp dir, removed when the test ends.
struct ScratchDir(PathBuf);

impl ScratchDir {
    fn new(tag: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("corpuskit-bundle-{tag}-{}", Uuid::new_v4()));
        std::fs::create_dir_all(&dir).expect("create scratch directory");
        ScratchDir(dir)
    }
}

impl Drop for ScratchDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn sample_chunk(source: &str, offset: usize, text: &str, ts: i64) -> Chunk {
    let hlc = HLC {
        physical_time: ts,
        logical_count: 0,
        node_id: 1,
    };
    let mut metadata = BTreeMap::new();
    metadata.insert("kind".into(), "test".into());
    Chunk::new(
        Uuid::new_v4(),
        source,
        offset,
        text.len(),
        text,
        hlc,
        metadata,
    )
}

/// 2^40 ms (2004-11-03). The packed 40-bit physical field wraps at every multiple of 2^40 ms.
const PACKED_FIELD_LIMIT_MILLIS: i64 = 1 << 40;

/// 2^41 ms (2039-09-07), the next multiple of 2^40 ms ahead of today.
const PACKED_FIELD_NEXT_LIMIT_MILLIS: i64 = 1 << 41;

/// Physical times either side of 2^40 ms: `EARLY_MILLIS` sits below it and the other two above it.
const EARLY_MILLIS: i64 = 1_099_511_627_700;

const MIDDLE_MILLIS: i64 = 1_099_511_627_800;

const LATE_MILLIS: i64 = 1_099_511_627_900;

/// Physical times either side of 2^41 ms: `BEFORE_2039_MILLIS` sits below it and `AFTER_2039_MILLIS` above it.
const BEFORE_2039_MILLIS: i64 = 2_199_023_255_452;

const AFTER_2039_MILLIS: i64 = 2_199_023_255_652;

/// Writes `chunks` in the order given and checks that `all_chunks` and `active_chunks_limited`
/// return them in physical order. The bounded branch takes one suppressed source; the paged branch
/// takes more suppressed sources than one bound list holds. Neither suppresses a filed chunk.
fn assert_physical_order_across_the_boundary(store: &BundleStore, label: &str) {
    let expected = vec![EARLY_MILLIS, MIDDLE_MILLIS, LATE_MILLIS, BEFORE_2039_MILLIS, AFTER_2039_MILLIS];
    let physical = |chunks: Vec<Chunk>| -> Vec<i64> {
        chunks.iter().map(|chunk| chunk.hlc.physical_time).collect()
    };

    let all = store.all_chunks(None).expect("all chunks");
    assert_eq!(physical(all), expected, "{label}: all_chunks must read in physical order");

    let one_suppressed: HashSet<String> = HashSet::from(["suppressed-source".to_string()]);
    let bounded = store.active_chunks_limited(10, &one_suppressed).expect("bounded active chunks");
    assert_eq!(physical(bounded), expected, "{label}: the bounded branch must read in physical order");

    let many_suppressed: HashSet<String> = (0..=persistence_kit::IN_LIST_CHUNK_SIZE)
        .map(|n| format!("suppressed-{n}"))
        .collect();
    let paged = store.active_chunks_limited(10, &many_suppressed).expect("paged active chunks");
    assert_eq!(physical(paged), expected, "{label}: the paged branch must read in physical order");
}

fn schema_test_storage(tag: &str) -> (ScratchDir, Arc<dyn Storage>) {
    let scratch = ScratchDir::new(tag);
    let storage: Arc<dyn Storage> = Arc::new(
        SqliteStorage::new(EstateConfiguration::new(
            Uuid::new_v4(),
            BackendConfiguration::Sqlite {
                path: scratch.0.join("estate.sqlite3").to_string_lossy().into_owned(),
                busy_timeout_secs: 5.0,
            },
        ))
        .expect("open sqlite estate"),
    );
    (scratch, storage)
}

fn assert_legacy_open_refused(storage: &Arc<dyn Storage>, version: i32) {
    assert!(matches!(
        storage.migrate(&BundleStore::schema_declaration()),
        Err(StorageError::MigrationFailed { version: v, .. }) if v == version
    ), "migration must refuse the stored version {version}");
    assert_ladder_hole(BundleStore::open(Arc::clone(storage)), version);
    assert_ladder_hole(Corpus::open_many(Arc::clone(storage), vec![EmbeddingModelConfig::Deterministic]), version);
    let mut engine = FederationSyncEngine::new(
        Arc::new(LocalIdentity::generate()), Arc::new(FederationRelay::new()),
    );
    assert_ladder_hole(CorpusKitSync::enable(
        &mut engine, CorpusSyncEngineKind::Federation, CorpusKitSync::manifest("test-zone"), Arc::clone(storage),
    ), version);
    assert_eq!(storage.current_schema_version_for("CorpusKit").unwrap(), version);
}

fn assert_ladder_hole<T>(result: Result<T, CorpusKitError>, version: i32) {
    match result {
        Err(CorpusKitError::StoreUnavailable(message)) => assert!(
            message.contains(&format!("declares no migration from stored schema version {version}")),
            "unexpected refusal: {message}"
        ),
        Err(error) => panic!("unexpected error: {error:?}"),
        Ok(_) => panic!("stored version {version} was accepted"),
    }
}

fn sqlite_columns(conn: &rusqlite::Connection, pragma: &str) -> Vec<String> {
    let mut statement = conn.prepare(pragma).unwrap();
    statement.query_map([], |row| row.get("name")).unwrap().collect::<Result<_, _>>().unwrap()
}

type SqliteSnapshot = BTreeMap<String, Vec<Vec<rusqlite::types::Value>>>;

fn sqlite_rows(conn: &rusqlite::Connection, sql: &str) -> Vec<Vec<rusqlite::types::Value>> {
    let mut statement = conn.prepare(sql).unwrap();
    let count = statement.column_count();
    statement.query_map([], |row| (0..count).map(|i| row.get(i)).collect())
        .unwrap().collect::<Result<_, _>>().unwrap()
}

/// A second, raw connection on the scratch estate, opened through the R-261 entry point
/// (`persistence_kit::sqlite_open_v2`), so the assertions read the file without the kit.
fn raw_estate_connection(scratch: &ScratchDir, flags: rusqlite::OpenFlags) -> rusqlite::Connection {
    persistence_kit::sqlite_open_v2(scratch.0.join("estate.sqlite3"), flags)
        .expect("sqlite initialisation refused")
        .expect("open raw connection")
}

fn sqlite_snapshot(scratch: &ScratchDir) -> SqliteSnapshot {
    let conn = raw_estate_connection(scratch, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY);
    let mut snapshot = BTreeMap::new();
    snapshot.insert("schema".into(), sqlite_rows(&conn,
        "SELECT type, name, tbl_name, sql FROM sqlite_master ORDER BY type, name"));
    let tables = sqlite_rows(&conn, "SELECT name FROM sqlite_master WHERE type = 'table' ORDER BY name");
    for row in tables {
        let rusqlite::types::Value::Text(table) = &row[0] else { panic!("table name is not text") };
        let quoted = table.replace('"', "\"\"");
        snapshot.insert(format!("columns:{table}"), sqlite_rows(&conn, &format!("PRAGMA table_info(\"{quoted}\")")));
        let list = format!("PRAGMA index_list(\"{quoted}\")");
        let indexes = sqlite_columns(&conn, &list);
        snapshot.insert(format!("indexes:{table}"), sqlite_rows(&conn, &list));
        for index in indexes {
            let quoted_index = index.replace('"', "\"\"");
            snapshot.insert(format!("index:{index}"), sqlite_rows(&conn, &format!("PRAGMA index_info(\"{quoted_index}\")")));
        }
        if ["chunks", "corpus_metadata", "removed_sources", "_storagekit_migrations"].contains(&table.as_str()) {
            snapshot.insert(format!("rows:{table}"), sqlite_rows(&conn, &format!("SELECT * FROM \"{quoted}\" ORDER BY rowid")));
        }
    }
    snapshot
}

fn assert_v3_columns_unchanged(scratch: &ScratchDir) {
    let conn = raw_estate_connection(scratch, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY);
    let columns = sqlite_columns(&conn, "PRAGMA table_info(chunks)");
    for name in ["physical_time", "logical_count", "node_id"] {
        assert!(!columns.iter().any(|column| column == name), "unexpected column {name}");
    }
    assert_eq!(sqlite_columns(&conn, "PRAGMA index_info(idx_chunks_hlc)"), ["hlc"]);
}

mod inserts_and_reads;
mod merkle_roots;
mod filing_time_order;
mod schema_version;
