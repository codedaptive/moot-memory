//! Reads and expunge prefer the exact physical copy.

use locus_kit::adjectives::AdjectiveSensitivity;
use locus_kit::kg_fact_identity_backfill;
use locus_kit::tunnel_operational::TunnelKind;
use persistence_kit::types::TypedValue;
use uuid::Uuid;

use super::support::{NOW, VECTOR_LOWER, VECTOR_UPPER, each_backend, lookup, plant_with, plant, tunnel, kg_fact, rows, record, set_column, bits, tid, strings, sorted};

// MARK: - 13. Exact physical copy preference

/// Outline ancestors follow the parent edge of the exact spelling asked for, when two physical
/// spellings of one source each carry a parent edge to a different parent.
#[test]
fn outline_ancestor_prefers_exact_endpoint_spelling() {
    each_backend("outline_ancestor_prefers_exact_endpoint_spelling", |backend| {
        let h = lookup(backend);
        let parent_upper = tid("outline-parent-of-upper");
        let parent_lower = tid("outline-parent-of-lower");
        let edge_upper = tid("outline-edge-upper");
        h.store.add_tunnel(&tunnel(&edge_upper, Some(VECTOR_UPPER), Some(parent_upper.as_str()), TunnelKind::Parent, 10, Some(1.0)))
            .expect("add parent edge");
        // The one-parent guard refuses a competing public edge, so the lowercase edge is planted through the row store.
        let mut edge = record(&h, "tunnels", &edge_upper);
        edge.insert("id".to_string(), TypedValue::Text(tid("outline-edge-lower")));
        edge.insert("sourceDrawerId".to_string(), TypedValue::Text(VECTOR_LOWER.to_string()));
        edge.insert("targetDrawerId".to_string(), TypedValue::Text(parent_lower.clone()));
        h.storage.row_store().insert("tunnels", edge).expect("plant lowercase parent edge");
        let from_lower = h.store.outline_ancestors(VECTOR_LOWER).unwrap_or_default();
        assert_eq!(from_lower, vec![parent_lower], "{backend:?}: the lowercase source's own parent is the ancestor");
        let from_upper = h.store.outline_ancestors(VECTOR_UPPER).unwrap_or_default();
        assert_eq!(from_upper, vec![parent_upper], "{backend:?}: the uppercase source's own parent is the ancestor");
    });
}

/// The identity backfill inherits each fact's bitmaps from the drawer copy its source spelling names,
/// when two physical copies of one drawer id carry different bitmaps.
#[test]
fn source_identity_join_prefers_exact_physical_copy() {
    each_backend("source_identity_join_prefers_exact_physical_copy", |backend| {
        let h = lookup(backend);
        plant_with(&h, VECTOR_LOWER, "lower body", AdjectiveSensitivity::Elevated, "001", None);
        plant_with(&h, VECTOR_UPPER, "upper body", AdjectiveSensitivity::Restricted, "001", None);
        let lower_fact = tid("identity-fact-lower");
        let upper_fact = tid("identity-fact-upper");
        h.store.add_kg_fact(&kg_fact(&lower_fact, VECTOR_LOWER)).expect("add lowercase-sourced fact");
        h.store.add_kg_fact(&kg_fact(&upper_fact, VECTOR_UPPER)).expect("add uppercase-sourced fact");
        // The pre-identity-column shape: both fact bitmaps zero, so inheritance applies to each.
        for fact in [&lower_fact, &upper_fact] {
            set_column(&h, "kg_facts", "id", fact, "adjectiveBitmap", TypedValue::Bitmap(0));
            set_column(&h, "kg_facts", "id", fact, "provenanceBitmap", TypedValue::Bitmap(0));
        }
        let lower_adj = bits(rows(&h, "drawers", "id", &[VECTOR_LOWER]).first().and_then(|r| r.get("adjectiveBitmap")));
        let upper_adj = bits(rows(&h, "drawers", "id", &[VECTOR_UPPER]).first().and_then(|r| r.get("adjectiveBitmap")));
        assert_ne!(lower_adj, upper_adj, "fixture: the two physical copies carry different bitmaps");
        let report = kg_fact_identity_backfill::run(h.storage.as_ref(), &|_: &str| Uuid::new_v4());
        assert_eq!(report.map(|r| r.inheritance_applied).unwrap_or(0), 2,
                   "{backend:?}: both facts inherit their drawer's bitmaps");
        let inherited = |fact: &str| bits(rows(&h, "kg_facts", "id", &[fact]).first().and_then(|r| r.get("adjectiveBitmap")));
        assert_eq!(inherited(&lower_fact), lower_adj,
                   "{backend:?}: the lowercase-sourced fact inherits the lowercase copy's bitmap");
        assert_eq!(inherited(&upper_fact), upper_adj,
                   "{backend:?}: the uppercase-sourced fact inherits the uppercase copy's bitmap");
    });
}

/// Expunge scrubs both eligible physical UUID copies in the fixture, each with an audit event.
/// A second fixture checks that a copy above the caller's unlock is skipped and left byte-identical.
/// A third checks that the erasure ledger holds one row for the drawer, whichever spelling each copy has.
#[test]
fn expunge_scrubs_other_uuid_copy_with_guards() {
    each_backend("expunge_scrubs_other_uuid_copy_with_guards", |backend| {
        // Both copies within the unlock: both are scrubbed and each scrub is on the audit trail.
        let h = lookup(backend);
        plant(&h, VECTOR_LOWER);
        plant(&h, VECTOR_UPPER);
        let audit_before = h.store.audit_events_for_row(VECTOR_LOWER).map(|e| e.len()).unwrap_or(0);
        let outcome = h.store.expunge_gated(VECTOR_LOWER, "test", None, NOW + 300_000, true, AdjectiveSensitivity::Secret, false);
        let scrubbed = outcome.as_ref().map(|o| {
            let mut ids = o.scrubbed_ids.clone();
            ids.sort();
            ids
        }).unwrap_or_default();
        assert_eq!(scrubbed, sorted(&[VECTOR_LOWER, VECTOR_UPPER]),
                   "{backend:?}: the expunge scrubs both physical copies it can reach");
        for row in rows(&h, "drawers", "id", &[VECTOR_LOWER, VECTOR_UPPER]) {
            assert_eq!(row.get("content"), Some(&TypedValue::Text(String::new())),
                       "{backend:?}: every scrubbed copy has its content emptied");
        }
        let audit_after = h.store.audit_events_for_row(VECTOR_LOWER).map(|e| e.len()).unwrap_or(0);
        assert_eq!(audit_after, audit_before + 2, "{backend:?}: each scrubbed copy has its audit event");

        // A copy above the unlock: the lowercase copy is scrubbed, the restricted uppercase copy is left byte-identical.
        let h = lookup(backend);
        plant(&h, VECTOR_LOWER);
        plant_with(&h, VECTOR_UPPER, "upper body", AdjectiveSensitivity::Restricted, "001", None);
        let upper_before = rows(&h, "drawers", "id", &[VECTOR_UPPER]);
        let audit_before = h.store.audit_events_for_row(VECTOR_LOWER).map(|e| e.len()).unwrap_or(0);
        let outcome = h.store.expunge_gated(VECTOR_LOWER, "test", None, NOW + 300_000, true, AdjectiveSensitivity::Elevated, false);
        let (skipped, scrubbed) = outcome
            .as_ref()
            .map(|o| (o.skipped_above_unlock, o.scrubbed_ids.clone()))
            .unwrap_or((usize::MAX, Vec::new()));
        assert_eq!(skipped, 1, "{backend:?}: the copy above the unlock is skipped and counted");
        assert_eq!(scrubbed, strings(&[VECTOR_LOWER]), "{backend:?}: only the copy within the unlock is scrubbed");
        assert_eq!(rows(&h, "drawers", "id", &[VECTOR_UPPER]), upper_before,
                   "{backend:?}: the copy above the unlock is byte-identical");
        let audit_after = h.store.audit_events_for_row(VECTOR_LOWER).map(|e| e.len()).unwrap_or(0);
        assert_eq!(audit_after, audit_before + 1, "{backend:?}: only the scrubbed copy is on the audit trail");

        // An uppercase caller id: the ledger keeps one row for the drawer, in the head's spelling.
        let h = lookup(backend);
        plant(&h, VECTOR_LOWER);
        plant(&h, VECTOR_UPPER);
        let outcome = h.store.expunge_gated(VECTOR_UPPER, "test", None, NOW + 300_000, true, AdjectiveSensitivity::Secret, false);
        assert!(outcome.is_ok(), "{backend:?}: the expunge succeeds: {outcome:?}");
        let scrubbed = outcome.as_ref().map(|o| {
            let mut ids = o.scrubbed_ids.clone();
            ids.sort();
            ids
        }).unwrap_or_default();
        assert_eq!(scrubbed, sorted(&[VECTOR_LOWER, VECTOR_UPPER]),
                   "{backend:?}: the uppercase head walks and scrubs the lowercase copy too");
        for row in rows(&h, "drawers", "id", &[VECTOR_LOWER, VECTOR_UPPER]) {
            assert_eq!(row.get("content"), Some(&TypedValue::Text(String::new())),
                       "{backend:?}: every scrubbed copy has its content emptied");
        }
        let ledger: Vec<_> = rows(&h, "erasure_ledger", "drawer_id", &[VECTOR_LOWER, VECTOR_UPPER])
            .into_iter()
            .map(|row| row.get("drawer_id").cloned())
            .collect();
        assert_eq!(ledger, vec![Some(TypedValue::Text(VECTOR_UPPER.to_string()))],
                   "{backend:?}: the walked lowercase copy adds no second ledger row");
    });
}
