use corpus_kit::basis_store::BasisStore;
use corpus_kit::corpus_provider_counts_store::CorpusProviderCountsStore;
use corpus_kit_providers::room_topic_store::*;
use persistence_kit::{BackendConfiguration, EstateConfiguration, SqliteStorage, Storage, Column, StoragePredicate, TypedValue};
use serde::Deserialize;
use std::{collections::HashSet, sync::{Arc, atomic::AtomicBool}};
use synapsekit::{VectorKind, VectorStore};
use uuid::Uuid;

use crate::scratch;
use scratch::ScratchDir;

const NOW: i64 = 1_790_000_000_000;
#[derive(Deserialize)] #[serde(rename_all="camelCase")]
struct Source { id:String, #[serde(rename="chestID")] chest_id:String, text:String, raw_state:i64, raw_sensitivity:i64 }
impl Source { fn document(&self)->RoomTopicDocument { RoomTopicDocument {id:self.id.clone(),chest_id:self.chest_id.clone(),revision:1,
    digest:format!("fixture-v1/{}/{}",self.id,self.text),text:self.text.clone(),raw_state:self.raw_state,raw_sensitivity:self.raw_sensitivity} } }
#[derive(Deserialize)] #[serde(rename_all="camelCase")]
struct Fixture { #[serde(rename="roomID")] room_id:String, #[serde(rename="otherRoomID")] other_room_id:String, query:String,
    rank:usize,max_iterations:usize,minimum_sources:usize,seed:u64,maximum_normalized_reconstruction_error:f64,numeric_matrix:Vec<Vec<f64>>,
    sources:Vec<Source>,excluded_sources:Vec<Source>,#[serde(rename="expectedFirstChestID")] expected_first_chest_id:String,
    admitted_vocabulary:Vec<String>,reliability_labels:Vec<String>,limit:usize }
impl Fixture {
    fn documents(&self)->Vec<RoomTopicDocument> {self.sources.iter().map(Source::document).collect()}
    fn allowed(&self)->HashSet<String> {self.sources.iter().map(|s|s.id.clone()).collect()}
    fn options(&self)->RoomTopicBuildOptions {RoomTopicBuildOptions {rank:self.rank,max_iterations:self.max_iterations,seed:self.seed,
        minimum_sources:self.minimum_sources,..Default::default()}}
}
fn fixture()->Fixture {serde_json::from_str(include_str!("../../../GeniusLocusKit/Tests/Fixtures/adr032033/P07-room-topics.json")).unwrap()}
/// An on-disk estate configuration and the guard that removes its directory.
fn configuration()->(EstateConfiguration,ScratchDir) {let scratch=ScratchDir::new("p07-topics");
    (EstateConfiguration::new(Uuid::new_v4(),BackendConfiguration::Sqlite {
    path:scratch.file("estate.sqlite"),busy_timeout_secs:5.}),scratch)}
fn open(config:EstateConfiguration)->(Arc<dyn Storage>,Arc<VectorStore>) {
    let storage:Arc<dyn Storage>=Arc::new(SqliteStorage::new(config).unwrap());
    let vectors=VectorStore::open_shared(storage.clone()).unwrap();
    storage.migrate(&BasisStore::schema_declaration()).unwrap();
    storage.migrate(&CorpusProviderCountsStore::schema_declaration()).unwrap();(storage,vectors)
}

#[test]
fn fit_rank_labels_and_durable_generation() {
    let f=fixture();let(config,_scratch)=configuration();let(storage,vectors)=open(config.clone());
    let store=RoomTopicStore::new(storage.clone(),vectors.clone());let documents=f.documents();let allowed=f.allowed();
    let built=store.build(&f.room_id,"fixture-membership-v1",&documents,&f.options(),NOW,||Ok(true),&AtomicBool::new(false)).unwrap();
    assert!(built.completed);assert_eq!(built.covered,f.sources.len());assert_eq!(built.rank,f.rank);
    assert!(built.iterations>0 && built.iterations<=f.max_iterations);
    let generation=built.new_generation.unwrap();assert!(!generation.is_empty());
    let error=f64::from(built.reconstruction_error);let cells:usize=f.numeric_matrix.iter().map(Vec::len).sum();
    let energy:f64=f.numeric_matrix.iter().flatten().map(|x|x*x).sum();
    assert!(error.is_finite() && error>=0.);
    assert!(error*error*cells as f64/energy<=f.maximum_normalized_reconstruction_error,
        "reconstruction tolerance does not depend on topic column permutation");
    let read=store.query(&f.room_id,&f.query,f.limit,&documents,Some(&allowed)).unwrap().unwrap();
    assert_eq!(read.generation,generation);assert_eq!(read.rank,f.rank);assert_eq!(read.model_id,format!("nmf-v1/{}",f.room_id));
    assert_eq!(read.chests.first().unwrap().chest_id,f.expected_first_chest_id);
    assert!(read.chests.iter().all(|c|c.score.is_finite() && c.score>=0. && c.source_ids.iter().all(|id|allowed.contains(id))));
    let labels:HashSet<_>=read.topics.iter().flat_map(|t|t.labels.iter().cloned()).collect();
    let vocabulary:HashSet<_>=f.admitted_vocabulary.iter().cloned().collect();
    assert!(!labels.is_empty() && labels.is_subset(&vocabulary));assert!(f.reliability_labels.iter().any(|label|labels.contains(label)));
    for chest in f.sources.iter().map(|s|&s.chest_id).collect::<HashSet<_>>() {
        let rows=storage.row_store().query("vectors",Some(&StoragePredicate::all(vec![
            StoragePredicate::Eq(Column::new("vectors","item_id"),TypedValue::Text(chest.clone())),
            StoragePredicate::Eq(Column::new("vectors","model_id"),TypedValue::Text(read.model_id.clone()))])),&[],None,None).unwrap();
        assert_eq!(rows.len(),1);let payload=vectors.get_payload(chest,3,&read.model_id).unwrap().unwrap();
        assert_eq!(payload.kind,VectorKind::Container);assert_eq!(payload.dim as usize,f.rank);
    }
    for source in &f.sources {
        let rows=storage.row_store().query("vectors",Some(&StoragePredicate::all(vec![
            StoragePredicate::Eq(Column::new("vectors","item_id"),TypedValue::Text(source.id.clone())),
            StoragePredicate::Eq(Column::new("vectors","model_id"),TypedValue::Text(read.model_id.clone()))])),&[],None,None).unwrap();
        assert!(rows.is_empty(),"no per-source NMF vector family");
    }
    storage.close().unwrap();drop(store);drop(vectors);drop(storage);
    let(storage,vectors)=open(config);let reopened=RoomTopicStore::new(storage.clone(),vectors);
    let restored=reopened.query(&f.room_id,&f.query,f.limit,&documents,Some(&allowed)).unwrap().unwrap();
    assert_eq!(restored.generation,generation);
    assert_eq!(restored.chests.iter().map(|c|&c.chest_id).collect::<Vec<_>>(),read.chests.iter().map(|c|&c.chest_id).collect::<Vec<_>>());
    assert_eq!(restored.topics.iter().map(|t|&t.labels).collect::<Vec<_>>(),read.topics.iter().map(|t|&t.labels).collect::<Vec<_>>());
    storage.close().unwrap();
}

#[test]
fn source_changes_invalidate_whole_room() {
    let f=fixture();let(config,_scratch)=configuration();let(storage,vectors)=open(config);let store=RoomTopicStore::new(storage.clone(),vectors);
    let docs=f.documents();let allowed=f.allowed();
    assert!(store.build(&f.room_id,"v1",&docs,&f.options(),NOW,||Ok(true),&AtomicBool::new(false)).unwrap().completed);
    let mut rewrite=docs.clone();rewrite[0].revision=2;rewrite[0].digest="changed-v2".into();rewrite[0].text="revised vocabulary".into();
    let mut private=docs.clone();private[0].revision=2;private[0].digest="changed-v2".into();private[0].raw_sensitivity=32;
    let mut rebin=docs.clone();rebin[0].revision=2;rebin[0].digest="changed-v2".into();rebin[0].chest_id=docs[3].chest_id.clone();
    for current in [rewrite,docs[1..].to_vec(),private,rebin] {
        assert!(store.query(&f.room_id,&f.query,f.limit,&current,Some(&allowed)).unwrap().is_none());
    }
    assert!(store.query(&f.other_room_id,&f.query,f.limit,&docs,Some(&allowed)).unwrap().is_none());storage.close().unwrap();
}

#[test]
fn interrupted_build_and_minimum_floor() {
    let f=fixture();let(config,_scratch)=configuration();let(storage,vectors)=open(config);let store=RoomTopicStore::new(storage.clone(),vectors);
    let docs=f.documents();let allowed=f.allowed();let short=&docs[..f.minimum_sources-1];
    let under=store.build(&f.room_id,"under-floor",short,&f.options(),NOW,||Ok(true),&AtomicBool::new(false)).unwrap();
    assert!(!under.completed && under.new_generation.is_none());assert!(store.query(&f.room_id,&f.query,f.limit,short,Some(&allowed)).unwrap().is_none());
    let initial=store.build(&f.room_id,"v1",&docs,&f.options(),NOW,||Ok(true),&AtomicBool::new(false)).unwrap();let old=initial.new_generation.unwrap();
    for cancellation in [true,false] {
        let refused=store.build(&f.room_id,"attempt-v2",&docs,&f.options(),NOW+1000,||Ok(cancellation),&AtomicBool::new(cancellation)).unwrap();
        assert!(!refused.completed && refused.new_generation.is_none());
        assert_eq!(store.query(&f.room_id,&f.query,f.limit,&docs,Some(&allowed)).unwrap().unwrap().generation,old);
    }
    storage.close().unwrap();
}

#[test]
fn private_cohort_and_authorized_evidence() {
    let f=fixture();let(config,_scratch)=configuration();let(storage,vectors)=open(config);let store=RoomTopicStore::new(storage.clone(),vectors);
    let docs=f.documents();
    for excluded in &f.excluded_sources {
        let mut contaminated=docs.clone();contaminated.push(excluded.document());
        assert!(store.build(&f.room_id,"private-cohort",&contaminated,&f.options(),NOW,||Ok(true),&AtomicBool::new(false)).is_err());
    }
    store.build(&f.room_id,"v1",&docs,&f.options(),NOW,||Ok(true),&AtomicBool::new(false)).unwrap();
    let only_orchard:HashSet<_>=f.sources.iter().filter(|s|s.chest_id!=f.expected_first_chest_id).map(|s|s.id.clone()).collect();
    let read=store.query(&f.room_id,&f.query,1,&docs,Some(&only_orchard)).unwrap().unwrap();
    assert!(read.chests.iter().all(|c|c.chest_id!=f.expected_first_chest_id && c.source_ids.iter().all(|id|only_orchard.contains(id))));
    assert!(store.query(&f.room_id,&f.query,f.limit,&docs,Some(&HashSet::new())).unwrap().unwrap().chests.is_empty());
    storage.close().unwrap();
}

#[test]
fn membership_drift_uses_ten_percent_and_rebin_is_immediate() {
    let f = fixture(); let (config, _scratch) = configuration(); let (storage, vectors) = open(config);
    let store = RoomTopicStore::new(storage.clone(), vectors);
    let source = f.documents();
    let documents: Vec<_> = (0..20).map(|i| { let mut row = source[i % source.len()].clone();
        row.id = format!("member-{i}"); row.digest = format!("v1-{i}"); row }).collect();
    assert!(store.build(&f.room_id, "twenty", &documents, &f.options(), NOW, || Ok(true), &AtomicBool::new(false)).unwrap().completed);
    let mut added = documents.clone(); let mut row = documents[0].clone(); row.id = "new-1".into(); added.push(row.clone());
    assert!(!store.needs_rebuild(&f.room_id, &added).unwrap());
    row.id = "new-2".into(); added.push(row);
    assert!(store.needs_rebuild(&f.room_id, &added).unwrap());
    let mut moved = documents.clone(); moved[0].chest_id = "moved-chest".into();
    assert!(store.needs_rebuild(&f.room_id, &moved).unwrap());
    storage.close().unwrap();
}
