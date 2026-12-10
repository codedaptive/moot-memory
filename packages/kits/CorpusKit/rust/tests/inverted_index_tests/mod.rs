// Inverted index tests, one subject per child module (declared at the end of this file).
// Past 150 lines: the header and the setup inverted_index_tests's child test modules share; one file keeps the helpers they share.
// inverted_index_tests
//
// Conformance tests for InvertedIndex (WAND / BMW), BM25Weighting,
// and InvertedIndexStore (persistence round-trip; the re-index replace tests
// on InMemory and SQLite).
//
// Test vectors from retrieval algorithms reference §2.9 (SPARSE-1..4).
// InvertedIndexStore tests run on a real SQLite estate storage; the
// re-index replace tests run on both InMemory and SQLite.

use corpus_kit::{
    Algorithm, BM25Parameters, BM25Weighting, ImpactPosting, InvertedIndex,
    InvertedIndexStore, QUANT_SCALE, TermFreqTable, quantize_impact,
};
use persistence_kit::{
    BackendConfiguration, EstateConfiguration, IsolationLevel, SqliteStorage, Storage, TypedValue,
};
use std::collections::HashMap;
use std::sync::Arc;

// MARK: — Helpers

fn make_index(raw: Vec<(u32, Vec<(&str, i32)>)>, num_docs: usize) -> InvertedIndex {
    let mut postings: HashMap<u32, Vec<ImpactPosting>> = HashMap::new();
    for (term_id, pairs) in raw {
        postings.insert(
            term_id,
            pairs.into_iter()
                .map(|(id, imp)| ImpactPosting { item_id: id.to_owned(), impact: imp })
                .collect(),
        );
    }
    InvertedIndex::new(postings, num_docs)
}

fn bm25_query(term_ids: &[u32]) -> Vec<(u32, i32)> {
    term_ids.iter().map(|&id| (id, QUANT_SCALE)).collect()
}

/// A SQLite estate file in a fresh temp directory, removed on drop.
struct TempEstate {
    dir: std::path::PathBuf,
}

impl TempEstate {
    fn new(tag: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("iix-{tag}-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).expect("temp dir");
        TempEstate { dir }
    }

    fn path(&self) -> String {
        self.dir.join("estate.sqlite").to_string_lossy().into_owned()
    }

    /// Open (or reopen) the estate storage on this file.
    fn storage(&self) -> Arc<dyn Storage> {
        let config = EstateConfiguration::new(
            uuid::Uuid::new_v4(),
            BackendConfiguration::Sqlite { path: self.path(), busy_timeout_secs: 5.0 },
        );
        Arc::new(SqliteStorage::new(config).expect("open sqlite"))
    }
}

impl Drop for TempEstate {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

// MARK: — InvertedIndexStore SQLite round-trip tests

fn tokens(words: &[&str]) -> Vec<String> {
    words.iter().map(|s| s.to_string()).collect()
}

/// Deterministic multi-block corpus: every list is longer than `BLOCK_SIZE`
/// (128) so Block-Max WAND actually skips blocks. Block 0 (d0000..d0127) is
/// rich (large common and medium impacts) so the top-k threshold is set high
/// early; every later block is poor, so its block-max bound falls under the
/// threshold and BMW skips it. The rare term carries a very large impact in
/// three documents, two of them inside poor blocks (d0400, d0690). A block
/// skip that carries the common/medium lists past a rare-term document makes
/// that document score WITHOUT their contribution (a partial score) or miss
/// it outright. Both the id order AND the integer scores of BMW must equal
/// the exhaustive oracle. Same corpus and seed as the Swift twin
/// (`InvertedIndexBlockMaxTests`).
fn block_skip_corpus() -> (InvertedIndex, Vec<(u32, i32)>) {
    // 64-bit LCG (Knuth MMIX constants) so both ports draw the same impacts.
    let mut state: u64 = 0xCAFE_BABE_DEAD_BEEF;
    let mut next = move |lo: i32, hi: i32| -> i32 {
        state = state.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        lo + ((state >> 33) % ((hi - lo + 1) as u64)) as i32
    };
    let docs = 700usize;
    let mut common: Vec<ImpactPosting> = Vec::with_capacity(docs);
    let mut medium: Vec<ImpactPosting> = Vec::new();
    let mut rare: Vec<ImpactPosting> = Vec::new();
    for i in 0..docs {
        let id = format!("d{i:04}");
        let rich = i < 128;
        common.push(ImpactPosting {
            item_id: id.clone(),
            impact: if rich { next(50, 60) } else { next(10, 40) },
        });
        if i % 3 == 0 {
            medium.push(ImpactPosting {
                item_id: id.clone(),
                impact: if rich { next(140, 150) } else { next(100, 120) },
            });
        }
        if i == 5 || i == 400 || i == 690 {
            rare.push(ImpactPosting { item_id: id, impact: 900 });
        }
    }
    let mut postings: HashMap<u32, Vec<ImpactPosting>> = HashMap::new();
    postings.insert(0, common);
    postings.insert(1, medium);
    postings.insert(2, rare);
    (InvertedIndex::new(postings, docs), bm25_query(&[0, 1, 2]))
}

/// A store over a fresh SQLite estate; the estate guard must outlive it.
fn open_sqlite_store() -> (InvertedIndexStore, TempEstate) {
    let estate = TempEstate::new("store");
    let store = InvertedIndexStore::open_for_storage(&estate.storage()).expect("open InvertedIndexStore");
    (store, estate)
}

/// The estate storages the replace tests run on: InMemory, and SQLite on a
/// temp file (its guard is returned so the file outlives the storage).
fn replace_backends() -> Vec<(&'static str, Arc<dyn Storage>, Option<TempEstate>)> {
    let in_memory: Arc<dyn Storage> = Arc::new(persistence_kit::inmemory::InMemoryStorage::new(
        EstateConfiguration::new(uuid::Uuid::new_v4(), BackendConfiguration::InMemory),
    ));
    let estate = TempEstate::new("replace");
    let sqlite = estate.storage();
    vec![("InMemory", in_memory, None), ("SQLite", sqlite, Some(estate))]
}

/// Every iix_termfreqs row as sorted (term, item_id, freq).
fn termfreq_rows(storage: &Arc<dyn Storage>) -> Vec<(String, String, i64)> {
    let rows = storage
        .row_store()
        .query_projected("iix_termfreqs", &["term", "item_id", "freq"], None, &[], None, None)
        .expect("read iix_termfreqs");
    let mut out: Vec<(String, String, i64)> = rows
        .iter()
        .map(|row| match (row.get("term"), row.get("item_id"), row.get("freq")) {
            (Some(TypedValue::Text(t)), Some(TypedValue::Text(i)), Some(TypedValue::Int(f))) => {
                (t.clone(), i.clone(), *f)
            }
            other => panic!("unexpected iix_termfreqs row shape: {other:?}"),
        })
        .collect();
    out.sort();
    out
}

/// Every iix_doclens row as sorted (item_id, length).
fn doclen_rows(storage: &Arc<dyn Storage>) -> Vec<(String, i64)> {
    let rows = storage
        .row_store()
        .query_projected("iix_doclens", &["item_id", "length"], None, &[], None, None)
        .expect("read iix_doclens");
    let mut out: Vec<(String, i64)> = rows
        .iter()
        .map(|row| match (row.get("item_id"), row.get("length")) {
            (Some(TypedValue::Text(i)), Some(TypedValue::Int(l))) => (i.clone(), *l),
            other => panic!("unexpected iix_doclens row shape: {other:?}"),
        })
        .collect();
    out.sort();
    out
}

fn tf_rows(rows: &[(&str, &str, i64)]) -> Vec<(String, String, i64)> {
    let mut out: Vec<_> = rows.iter().map(|(t, i, f)| (t.to_string(), i.to_string(), *f)).collect();
    out.sort();
    out
}

fn dl_rows(rows: &[(&str, i64)]) -> Vec<(String, i64)> {
    let mut out: Vec<_> = rows.iter().map(|(i, l)| (i.to_string(), *l)).collect();
    out.sort();
    out
}

const DOC1_V1: &[&str] = &["alpha", "alpha", "beta", "gamma"];

const DOC1_V2: &[&str] = &["alpha", "beta", "beta", "beta", "delta"];

const DOC2: &[&str] = &["gamma", "beta"];

fn expected_v1_termfreqs() -> Vec<(String, String, i64)> {
    tf_rows(&[
        ("alpha", "doc-1", 2),
        ("beta", "doc-1", 1),
        ("beta", "doc-2", 1),
        ("gamma", "doc-1", 1),
        ("gamma", "doc-2", 1),
    ])
}

fn expected_v2_termfreqs() -> Vec<(String, String, i64)> {
    tf_rows(&[
        ("alpha", "doc-1", 1),
        ("beta", "doc-1", 3),
        ("beta", "doc-2", 1),
        ("delta", "doc-1", 1),
        ("gamma", "doc-2", 1),
    ])
}

const ZIPF_DOCS: usize = 20_000;

const ZIPF_TERMS: usize = 2_000;

const ZIPF_SEED: u64 = 0x5EED_B10C_4A11_0001;

/// FNV-1a of every exhaustive top-50 list; the Swift twin pins the same value.
const ZIPF_FINGERPRINT: u64 = 18_177_740_648_864_737_282;

/// 64-bit LCG (Knuth MMIX constants), drawing `(state >> 33) % bound`.
struct ZipfLcg {
    state: u64,
}

impl ZipfLcg {
    fn next(&mut self, bound: usize) -> usize {
        self.state = self.state.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        ((self.state >> 33) % bound as u64) as usize
    }

    /// `count` distinct term ids: one draw in four from the 100 most frequent
    /// terms, three in four uniform over every term.
    fn query_terms(&mut self, count: usize, term_count: usize) -> Vec<u32> {
        let mut terms: Vec<u32> = Vec::new();
        while terms.len() < count {
            let term = (if self.next(4) == 0 { self.next(100) } else { self.next(term_count) }) as u32;
            if !terms.contains(&term) { terms.push(term); }
        }
        terms
    }
}

/// Term t occurs in min(20,000, 30,000 / (t + 1)) documents at
/// `(j * a + b) % 20,000` with `a` coprime to 20,000; impacts 1..=50. Then
/// 30 queries of 5 + 40q/29 terms drawn from the state the index leaves.
fn zipf_corpus() -> &'static (InvertedIndex, Vec<Vec<u32>>) {
    static CORPUS: std::sync::OnceLock<(InvertedIndex, Vec<Vec<u32>>)> = std::sync::OnceLock::new();
    CORPUS.get_or_init(|| {
        let mut rng = ZipfLcg { state: ZIPF_SEED };
        let mut postings: HashMap<u32, Vec<ImpactPosting>> = HashMap::new();
        for t in 0..ZIPF_TERMS {
            let df = ZIPF_DOCS.min(30_000 / (t + 1));
            // Odd and not a multiple of 5: coprime to 20,000 = 2^5 * 5^4.
            let mut a = rng.next(ZIPF_DOCS) | 1;
            while a % 5 == 0 { a += 2; }
            let b = rng.next(ZIPF_DOCS);
            let list = (0..df)
                .map(|j| ImpactPosting {
                    item_id: format!("d{:05}", (j * a + b) % ZIPF_DOCS),
                    impact: 1 + rng.next(50) as i32,
                })
                .collect();
            postings.insert(t as u32, list);
        }
        let queries = (0..30).map(|q| rng.query_terms(5 + (q * 40) / 29, ZIPF_TERMS)).collect();
        (InvertedIndex::new(postings, ZIPF_DOCS), queries)
    })
}

fn zipf_key(hits: &[corpus_kit::SparseHit]) -> Vec<String> {
    hits.iter()
        .map(|h| format!("{}:{}", h.item_id, (h.impact * QUANT_SCALE as f32).round() as i64))
        .collect()
}

fn fnv1a(lines: &[String]) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for line in lines {
        for byte in line.bytes().chain(std::iter::once(b';')) {
            h ^= u64::from(byte);
            h = h.wrapping_mul(0x0000_0100_0000_01B3);
        }
    }
    h
}

mod sparse_ranking;
mod edge_cases;
mod store;
mod zipf;
mod batches;
