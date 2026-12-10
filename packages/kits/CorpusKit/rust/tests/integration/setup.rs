// The integration program's one setup module: the RI engine and reindex-basis Fixture most cases
// start from, the young-slot engines (RI plus LSA, attached, passages) and the passage-settle fixture.
// Past 150 lines: the folder's one setup file; the case files share its engines and fixtures, so one file keeps them in one place.
use std::sync::Arc;

use corpus_kit::{BasisStore, CorpusContentEngine, CorpusContentStore, CorpusDocumentStore, EmbeddingModelConfig};
use corpus_kit_providers::{LsaProvider, RandomIndexingProvider};
use persistence_kit::{BackendConfiguration, EstateConfiguration, SqliteStorage, Storage};
use synapsekit::VectorStore;
#[cfg(feature = "standalone-passages")]
use std::sync::Mutex;
#[cfg(feature = "standalone-passages")]
use corpus_kit::{ContentIndexJob, CorpusContentChange};
#[cfg(feature = "standalone-passages")]
use persistence_kit::inmemory::InMemoryStorage;
#[cfg(feature = "standalone-passages")]
use persistence_kit::{Column, StoragePredicate, TypedValue};

pub(super) const NOW: i64 = 1_700_000_000_000;
pub(super) const MODEL: &str = "random-indexing-v1";
pub(super) const LSA: &str = "lsa-v1";
pub(super) const VERSION: &str = "1.1.0";
const QUERY: &str = "harbour ferry lantern";

pub(super) fn open_engine(storage: &Arc<dyn Storage>) -> CorpusContentEngine {
    CorpusContentEngine::standalone_on(
        Arc::clone(storage),
        vec![EmbeddingModelConfig::RandomIndexing {
            provider: Box::new(RandomIndexingProvider::new()),
        }],
    ).expect("open engine")
}

pub(super) struct Fixture {
    pub storage: Arc<dyn Storage>,
    pub vectors: Arc<VectorStore>,
    pub engine: CorpusContentEngine,
    pub old: Vec<f32>,
    pub basis: Vec<u8>,
    pub generation: i64,
    _scratch: crate::scratch::ScratchDir,
}

impl Fixture {
    pub fn new() -> Self {
        let scratch = crate::scratch::ScratchDir::new("reindex-basis");
        let storage: Arc<dyn Storage> = Arc::new(SqliteStorage::new(EstateConfiguration::new(
            uuid::Uuid::new_v4(),
            BackendConfiguration::Sqlite { path: scratch.file("estate.sqlite3"), busy_timeout_secs: 5.0 },
        )).expect("open storage"));
        let engine = open_engine(&storage);
        let documents = CorpusDocumentStore::new(Arc::clone(&storage));
        for (id, text) in [
            ("a", "harbour ferry lantern tide anchor vessel quay water"),
            ("b", "copper forest mountain trail river valley meadow sky"),
            ("c", "harbour ferry sail wind vessel ocean shore"),
        ] {
            documents.put(text, id, NOW).expect("put initial document");
        }
        engine.reindex(NOW).expect("publish first generation");
        let vectors = VectorStore::shared_for(Arc::clone(&storage), VectorStore::default_sidecar_path(&storage))
            .expect("shared vector store");
        let generation = vectors.serving_generation(MODEL).expect("serving generation");
        assert_eq!(generation, 1, "first reindex publishes G1");
        let old = query(&engine);
        let basis = basis(&storage);
        Self { storage, vectors, engine, old, basis, generation, _scratch: scratch }
    }

    pub fn add_documents(&self) {
        let documents = CorpusDocumentStore::new(Arc::clone(&self.storage));
        for (id, text) in [
            ("d", "harbour ferry lantern galaxy planet astronomy telescope stars"),
            ("e", "harbour ferry lantern orchard garden apple blossom petals"),
            ("f", "harbour ferry lantern music violin concert orchestra melody"),
        ] {
            documents.put(text, id, NOW + 1).expect("put new document");
        }
    }
}

pub(super) fn query(engine: &CorpusContentEngine) -> Vec<f32> {
    engine.embed_query_per_signal(QUERY).remove(MODEL).expect("query vector")
}

pub(super) fn basis(storage: &Arc<dyn Storage>) -> Vec<u8> {
    BasisStore::new(Arc::clone(storage)).load(MODEL, VERSION).expect("load basis")
        .expect("trained basis").basis
}

pub(super) fn open_both(storage: &Arc<dyn Storage>) -> CorpusContentEngine {
    CorpusContentEngine::standalone_on(Arc::clone(storage), vec![
        EmbeddingModelConfig::RandomIndexing { provider: Box::new(RandomIndexingProvider::new()) },
        EmbeddingModelConfig::Lsa { provider: Box::new(LsaProvider::default_new()) },
    ]).unwrap()
}

pub(super) fn open_attached_both(storage: &Arc<dyn Storage>) -> CorpusContentEngine {
    use corpus_kit::{CorpusContentConfiguration, CorpusContentSource, CorpusDocumentStore,
        CorpusIndexUnitPolicy, CorpusOperatingMode};
    CorpusContentEngine::open(
        Arc::clone(storage),
        CorpusContentConfiguration::new(CorpusOperatingMode::Attached, CorpusIndexUnitPolicy::WholeContent).unwrap(),
        Arc::new(CorpusDocumentStore::new(Arc::clone(storage))) as Arc<dyn CorpusContentSource>,
        vec![
            EmbeddingModelConfig::RandomIndexing { provider: Box::new(RandomIndexingProvider::new()) },
            EmbeddingModelConfig::Lsa { provider: Box::new(LsaProvider::default_new()) },
        ],
    ).unwrap()
}

#[cfg(feature = "standalone-passages")]
pub(super) fn open_passages(storage: &Arc<dyn Storage>, both: bool) -> CorpusContentEngine {
    use corpus_kit::CorpusIndexUnitPolicy;
    let mut models = vec![EmbeddingModelConfig::RandomIndexing {
        provider: Box::new(RandomIndexingProvider::new()),
    }];
    if both {
        models.push(EmbeddingModelConfig::Lsa { provider: Box::new(LsaProvider::default_new()) });
    }
    CorpusContentEngine::standalone_on_with_policy(
        Arc::clone(storage), CorpusIndexUnitPolicy::TokenWindows { window_tokens: 4, overlap_tokens: 1 }, models,
    ).unwrap()
}

#[cfg(feature = "standalone-passages")]
pub(super) fn fixture() -> (Arc<CorpusContentEngine>, CorpusDocumentStore, Arc<dyn Storage>) {
    let storage: Arc<dyn Storage> = Arc::new(InMemoryStorage::with_estate(uuid::Uuid::new_v4()));
    let engine = Arc::new(open_passages(&storage, false));
    let documents = CorpusDocumentStore::new(Arc::clone(&storage));
    documents.put("harbour ferry lantern tide anchor vessel quay water", "a", NOW).unwrap();
    documents.put("copper forest mountain trail river valley meadow sky", "b", NOW).unwrap();
    engine.reindex(NOW).unwrap();
    assert_eq!(BasisStore::new(Arc::clone(&storage)).trained_chunk_count(MODEL, VERSION).unwrap(), Some(2));
    assert_eq!(engine.indexed_content_ids().unwrap().len(), 2);
    assert_eq!(engine.covered_count(MODEL).unwrap(), Some(2));
    (engine, documents, storage)
}

#[cfg(feature = "standalone-passages")]
pub(super) fn enqueue_and_assert_settled(
    engine: &Arc<CorpusContentEngine>,
    documents: &CorpusDocumentStore,
    storage: &Arc<dyn Storage>,
) {
    let encoded = Arc::new(Mutex::new(Vec::<String>::new()));
    let observed = Arc::clone(&encoded);
    engine.set_on_encoded(move |ids, _, _| observed.lock().unwrap().extend_from_slice(ids));
    let record = documents.put("silver orchard blossoms garden meadow sunshine petals birds", "c", NOW).unwrap();
    let job = ContentIndexJob::from_change(&CorpusContentChange::Upsert {
        id: record.id, revision: record.revision, digest: record.digest,
    }, None);
    engine.enqueue_change(&job, NOW).unwrap();
    let queue = engine.weak_ingest_queue().expect("mounted queue").upgrade().expect("live queue");
    engine.await_ingest_drain().unwrap();

    // The mounted worker may take the job first, so inspect completed jobs rather than a drain count.
    let queue = queue.downcast_ref::<queuekit::QueueKit<Box<dyn queuekit::QueueBackend>>>()
        .expect("content queue type");
    assert_eq!(queue.completed(Some(&corpus_kit::content_engine_queue::content_encode_stream_id())).unwrap().len(), 1);
    assert!(encoded.lock().unwrap().iter().any(|id| id == "c"));
    assert_eq!(engine.ingest_queue_depth().unwrap(), (0, 0));
    assert_eq!(BasisStore::new(Arc::clone(storage)).trained_chunk_count(MODEL, VERSION).unwrap(), Some(3));
    assert_eq!(engine.covered_count(MODEL).unwrap(), Some(3));
    let passages = StoragePredicate::Eq(
        Column::new("corpus_passages", "content_id"), TypedValue::Text("c".into()),
    );
    assert_eq!(storage.row_store().count("corpus_passages", Some(&passages)).unwrap(), 3);
}
