//! Shared setup for the `fact_derivation_acceptance_source_tests` tests.
//!
//! One support file per test folder holds every helper two or more of its test files use,
//! so this file runs past 150 lines.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use locus_kit::drawer_operational::CaptureChannel;
use locus_kit::drawer_store::DrawerStore;
use locus_kit::drawer_store_inmemory::InMemoryDrawerStore;
use locus_kit::error::LocusKitError;
use locus_kit::estate::Estate;
use locus_kit::estate_types::{LatticeAnchor, OwnerCredentials};
use locus_kit::fact_derivation_acceptance_source::{FactDerivationAcceptancePointer, FactDerivationAcceptanceSource};
use locus_kit::fact_derivation_binding::{FactDerivationBindingStore, FactDerivationPublicationContext, FactDerivationSourceGuard};
use locus_kit::frames::CaptureFrame;
use locus_kit::kg_fact::KGFact;
use persistence_kit::*;
use persistence_kit::inmemory::InMemoryStorage;
use persistence_kit::schema::{ColumnDeclaration, SchemaDeclaration, TableDeclaration};
use uuid::Uuid;

pub(super) const NOW: i64 = 1_790_000_000_000;

/// The GLK ledger kit id and the two GLK tables the source replaces.
pub(super) const GLK_FORMAT_KIT: &str = "GLKEstateFormat";
pub(super) const GLK_FORMAT_TABLE: &str = "glk_estate_format";
pub(super) const ACCEPTANCE_TABLE: &str = "derivation_acceptance";

/// Answers pointer questions from a fixed map keyed by work-key digest. The
/// format question answers `true`; the estates these tests use carry the
/// binding ledger, so the probe never asks it.
pub(super) struct PointerSource {
    pub(super) pointers: BTreeMap<String, FactDerivationAcceptancePointer>,
}

impl FactDerivationAcceptanceSource for PointerSource {
    fn carries_binding_protocol_by_estate_format(&self) -> Result<bool, LocusKitError> {
        Ok(true)
    }

    fn acceptance_pointer(&self, work_key_digest: &str) -> Result<Option<FactDerivationAcceptancePointer>, LocusKitError> {
        Ok(self.pointers.get(work_key_digest).cloned())
    }
}

// --- Fixtures -------------------------------------------------------------------

/// A bare in-memory storage: no binding ledger, no binding table, no GLK ledger.
pub(super) fn bare_storage() -> Arc<dyn Storage> {
    Arc::new(InMemoryStorage::new(EstateConfiguration::new(Uuid::new_v4(), BackendConfiguration::InMemory)))
}

/// The `derivation_acceptance` pointer table the direct read queries. `src/` does
/// not declare it, so the fixture declares the three columns the read uses (as
/// `r122_reader_agreement_tests.rs` does).
pub(super) fn acceptance_schema() -> SchemaDeclaration {
    SchemaDeclaration::new("R305DerivationAcceptanceFixture", 1, vec![TableDeclaration::new(
        ACCEPTANCE_TABLE,
        vec![
            ColumnDeclaration::text("work_key_digest"),
            ColumnDeclaration::text("result_id"),
            ColumnDeclaration::text("source_revision_digest"),
        ],
        vec!["work_key_digest".into()],
    )])
}

/// An in-memory estate with the binding schema opened, so the protocol probe is
/// true by the binding ledger. Returns the store, the estate and its storage.
pub(super) fn bound_estate(owner: &str) -> (Arc<InMemoryDrawerStore>, Estate, Arc<dyn Storage>) {
    let store = Arc::new(InMemoryDrawerStore::new(NOW, None).expect("drawer store"));
    let storage = store.storage().expect("storage");
    storage.open(&FactDerivationBindingStore::schema_declaration()).expect("binding schema");
    let estate = Estate::create(Arc::clone(&store) as Arc<dyn DrawerStore>, OwnerCredentials::new(owner), None)
        .expect("estate");
    (store, estate, storage)
}

/// The SHA-256 hex digest the binding store compares a fact's source digest to.
pub(super) fn digest(text: &str) -> String {
    substrate_kernel::sha256::hash(text.as_bytes()).iter().map(|b| format!("{b:02x}")).collect()
}

/// Captures one source drawer holding `content` at `at` and returns its id.
pub(super) fn capture(estate: &Estate, content: &str, at: i64) -> String {
    estate
        .capture(CaptureFrame::new(content, CaptureChannel::Typed, "r305", LatticeAnchor::udc("004"), "r305-fixture", "r305-test"), at)
        .expect("capture source")
        .id
}

/// Files one living fact labelled `label` on `source_id`, whose evidence and
/// digest are `content`, and returns it.
pub(super) fn add_fact(estate: &Estate, source_id: &str, content: &str, label: &str, at: i64) -> KGFact {
    let mut fact = KGFact::new(format!("r305-{label}"), format!("subject {label}"), "r305_predicate".into(),
        format!("object {label}"), source_id.to_string(), at);
    fact.added_by = "r305-fixture".into();
    fact.evidence_quote = content.to_string();
    fact.evidence_start = 0;
    fact.evidence_end = content.chars().count() as i64;
    fact.evidence_start_utf8_byte = 0;
    fact.evidence_end_utf8_byte = content.len() as i64;
    fact.source_digest = digest(content);
    fact.extractor_provider_id = "fixture".into();
    fact.extractor_model_id = "fixture".into();
    fact.extractor_model_version = "1".into();
    fact.extraction_schema_version = "r305-v1".into();
    estate.add_kg_fact(&fact).expect("insert KGFact");
    fact
}

/// The binding identity of one fixture fact: its work key, result and revision.
pub(super) struct Binding {
    pub(super) work_key: String,
    pub(super) result_id: String,
    pub(super) revision: String,
}

impl Binding {
    /// The binding of fixture fact `label`.
    pub(super) fn of(label: &str) -> Self {
        Binding { work_key: format!("work-{label}"), result_id: format!("result-{label}"), revision: format!("revision-{label}") }
    }

    /// The pointer that accepts this binding.
    pub(super) fn accepting_pointer(&self) -> FactDerivationAcceptancePointer {
        FactDerivationAcceptancePointer::new(self.result_id.clone(), self.revision.clone())
    }
}

/// Captures a source holding `content`, files fact `label` on it and publishes
/// its binding, so the fact passes the binding, marker and source checks.
pub(super) fn bound_fact(store: &dyn DrawerStore, estate: &Estate, storage: &dyn Storage, label: &str, at: i64) -> KGFact {
    let content = format!("r305 source {label}");
    let source_id = capture(estate, &content, at);
    let fact = add_fact(estate, &source_id, &content, label, at);
    let content_kind = store.get_drawer(&source_id).expect("get source").expect("source present").content_kind().raw_value();
    let binding = Binding::of(label);
    let context = FactDerivationPublicationContext::new(binding.result_id, binding.work_key, binding.revision, content_kind);
    let guard = FactDerivationSourceGuard { source_id, content, content_kind, adjective_bitmap: 0, provenance: 0 };
    FactDerivationBindingStore::publish(&context, std::slice::from_ref(&fact), &guard, storage.row_store().as_ref())
        .expect("publish derivation");
    fact
}

/// Writes one `derivation_acceptance` row for `work_key`.
pub(super) fn write_pointer_row(storage: &dyn Storage, work_key: &str, pointer: &FactDerivationAcceptancePointer) {
    storage.row_store().upsert(ACCEPTANCE_TABLE, BTreeMap::from([
        ("work_key_digest".to_string(), TypedValue::Text(work_key.to_string())),
        ("result_id".to_string(), TypedValue::Text(pointer.result_id.clone())),
        ("source_revision_digest".to_string(), TypedValue::Text(pointer.source_revision_digest.clone())),
    ]), &["work_key_digest".to_string()]).expect("acceptance pointer row");
}

/// The ids of `facts`, as a set.
pub(super) fn ids(facts: &[KGFact]) -> BTreeSet<String> {
    facts.iter().map(|f| f.id.clone()).collect()
}

/// Installs `source` on the estate and checks the install reports it installed.
pub(super) fn install(estate: &Estate, source: Arc<dyn FactDerivationAcceptanceSource>) {
    assert!(estate.install_fact_derivation_acceptance_source(Some(source)), "install reports a source installed");
}
