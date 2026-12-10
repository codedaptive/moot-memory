//! Source identity joins find the other spelling.

use locus_kit::kg_fact_identity_backfill;
use uuid::Uuid;

use super::support::{VECTOR_LOWER, VECTOR_UPPER, each_backend, lookup, plant, kg_fact, tid};

// MARK: - 11. Source identity joins

/// The identity backfill classifies a fact whose source is the other spelling of a local drawer as local.
#[test]
fn source_identity_join_matches_other_spelling() {
    each_backend("source_identity_join_matches_other_spelling", |backend| {
        let h = lookup(backend);
        plant(&h, VECTOR_UPPER);
        h.store.add_kg_fact(&kg_fact(&tid("identity-fact"), VECTOR_LOWER)).expect("add fact");
        let report = kg_fact_identity_backfill::run(h.storage.as_ref(), &|_: &str| Uuid::new_v4());
        let local = report.map(|r| r.local_drawer_ids).unwrap_or(0);
        assert_eq!(local, 1, "{backend:?}: the lowercase source resolves to the uppercase local drawer");
    });
}
