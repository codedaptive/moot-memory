// One behaviour's tests (the identity backfill classifying each fact into its column); 161 lines, stays whole under the small-files 300-line test rule.
use super::super::*;
use super::support::*;

#[test]
fn every_class_lands_in_its_own_column_and_second_run_is_idempotent() {
    let store = InMemoryDrawerStore::new(NOW, None).unwrap();

    // Local anchor drawer with nonzero bitmaps (inheritance source).
    let mut anchor = drawer("anchor-drawer");
    anchor.adjective_bitmap = ELEVATED_ADJECTIVE;
    anchor.provenance = 5;
    let anchor_id = anchor.id.clone();
    store.add_drawer(&anchor, NOW).unwrap();
    // The imported drawer the palace key resolves to (rule B evidence).
    let mut imported = drawer("imported-drawer");
    imported.lineage_id = palace_lineage();
    store.add_drawer(&imported, NOW).unwrap();

    // Host identities — one per compiled-in value.
    store.add_kg_fact(&fact("f-moot", "mootx01")).unwrap();
    store.add_kg_fact(&fact("f-aria", "aria-mcp-server")).unwrap();
    store.add_kg_fact(&fact("f-aria-old", "aria-mcp")).unwrap();
    store.add_kg_fact(&fact("f-gw", "Gateway")).unwrap();
    // Foreign palace key, in the importer shape used before the identity columns.
    store.add_kg_fact(&fact("f-palace", "drawer_alpha_0001")).unwrap();
    // Triple id, in the importer shape used before the identity columns: main fact plus its
    // temporal sibling, both carrying the triple's own id.
    store.add_kg_fact(&fact("f-triple", "t_fleet_0001")).unwrap();
    let mut temporal = fact("f-triple-temporal", "t_fleet_0001");
    temporal.subject = "t_fleet_0001".to_string();
    temporal.predicate = "temporal:valid_from".to_string();
    temporal.object = "2020-01-01".to_string();
    store.add_kg_fact(&temporal).unwrap();
    // Genuine local anchor, with verb-default bitmaps (all zero) from before the identity columns.
    store.add_kg_fact(&fact("f-local", &anchor_id)).unwrap();
    // Unclassifiable: matches no rule.
    store.add_kg_fact(&fact("f-mystery", "mystery-999")).unwrap();

    let storage: &Arc<dyn Storage> = store.storage();
    let report = run(storage.as_ref(), &palace_resolver).unwrap();

    assert_eq!(report.scanned, 9);
    assert_eq!(report.host_identities, 4);
    assert_eq!(report.foreign_palace_keys, 1);
    assert_eq!(report.triple_ids, 2);
    assert_eq!(report.local_drawer_ids, 1);
    assert_eq!(report.inheritance_applied, 1);
    assert_eq!(report.unclassified, 1);

    let get = |id: &str| store.get_kg_fact(id).unwrap().unwrap();
    for id in ["f-moot", "f-aria", "f-aria-old", "f-gw"] {
        let f = get(id);
        assert!(!f.added_by.is_empty() && f.source_drawer_id.is_empty());
    }
    let palace = get("f-palace");
    assert_eq!(palace.foreign_source_key, "drawer_alpha_0001");
    assert!(palace.source_drawer_id.is_empty());
    let triple = get("f-triple");
    assert_eq!(triple.foreign_record_id, "t_fleet_0001");
    assert!(triple.source_drawer_id.is_empty());
    // Local anchor kept, sensitivity inherited from the drawer.
    let local = get("f-local");
    assert_eq!(local.source_drawer_id, anchor_id);
    assert_eq!(local.adjective_bitmap, ELEVATED_ADJECTIVE);
    assert_eq!(local.provenance_bitmap, 5);
    // Unclassifiable untouched.
    let mystery = get("f-mystery");
    assert_eq!(mystery.source_drawer_id, "mystery-999");
    assert!(mystery.added_by.is_empty());

    // Second run: moved rows have left the scan set; what remains is
    // the local anchor (inheritance already applied, does not fire
    // again) and the mystery row. Nothing changes.
    let before = store.all_kg_facts_including_retired().unwrap();
    let second = run(storage.as_ref(), &palace_resolver).unwrap();
    assert_eq!(second.scanned, 2);
    assert_eq!(second.local_drawer_ids, 1);
    assert_eq!(second.unclassified, 1);
    assert_eq!(second.host_identities, 0);
    assert_eq!(second.inheritance_applied, 0);
    let after = store.all_kg_facts_including_retired().unwrap();
    assert_eq!(after, before, "a second run must change nothing");
}

#[test]
fn multi_match_stays_put() {
    let store = InMemoryDrawerStore::new(NOW, None).unwrap();
    let mut imported = drawer("imported-drawer");
    imported.lineage_id = palace_lineage();
    store.add_drawer(&imported, NOW).unwrap();

    // "t_ambiguous_0001" is BOTH a temporal subject (rule C) and — via
    // this test's resolver — a key resolving to an existing lineage
    // (rule B). Two matches → the value must not move.
    store.add_kg_fact(&fact("f-ambiguous", "t_ambiguous_0001")).unwrap();
    let mut temporal = fact("f-ambiguous-temporal", "");
    temporal.subject = "t_ambiguous_0001".to_string();
    temporal.predicate = "temporal:valid_to".to_string();
    store.add_kg_fact(&temporal).unwrap();

    let ambiguous_resolver = |key: &str| -> Uuid {
        if key == "t_ambiguous_0001" {
            palace_lineage()
        } else {
            Uuid::nil()
        }
    };
    let storage: &Arc<dyn Storage> = store.storage();
    let report = run(storage.as_ref(), &ambiguous_resolver).unwrap();

    assert_eq!(report.scanned, 1);
    assert_eq!(report.unclassified, 1);
    let f = store.get_kg_fact("f-ambiguous").unwrap().unwrap();
    assert_eq!(
        f.source_drawer_id, "t_ambiguous_0001",
        "a multi-match value must never be moved on a guess"
    );
}

#[test]
fn nonzero_bitmaps_are_never_clobbered() {
    let store = InMemoryDrawerStore::new(NOW, None).unwrap();
    let mut anchor = drawer("anchor-drawer");
    anchor.adjective_bitmap = 32 << 6; // restricted sensitivity, legal
    anchor.provenance = 7;
    let anchor_id = anchor.id.clone();
    store.add_drawer(&anchor, NOW).unwrap();

    // A retired fact (RowState withdrawn raw = 18): its bitmap is real
    // state, not the pre-identity-column default — inheritance must not touch it.
    let mut retired = fact("f-retired", &anchor_id);
    retired.adjective_bitmap = 18;
    store.add_kg_fact(&retired).unwrap();

    let storage: &Arc<dyn Storage> = store.storage();
    let report = run(storage.as_ref(), &null_resolver).unwrap();

    assert_eq!(report.local_drawer_ids, 1);
    assert_eq!(report.inheritance_applied, 0);
    let f = store.get_kg_fact("f-retired").unwrap().unwrap();
    assert_eq!(f.adjective_bitmap, 18);
    assert_eq!(f.provenance_bitmap, 0);
}

#[test]
fn retired_facts_are_still_migrated() {
    let store = InMemoryDrawerStore::new(NOW, None).unwrap();
    store.add_kg_fact(&fact("f-retired-host", "mootx01")).unwrap();
    store.withdraw_kg_fact("f-retired-host", "test-actor", None, NOW).unwrap();

    let storage: &Arc<dyn Storage> = store.storage();
    let report = run(storage.as_ref(), &null_resolver).unwrap();

    assert_eq!(report.host_identities, 1);
    let f = store.get_kg_fact("f-retired-host").unwrap().unwrap();
    assert_eq!(f.added_by, "mootx01");
    assert!(f.source_drawer_id.is_empty());
    // Retirement state preserved through the move.
    assert_eq!(f.adjective_bitmap & 0x3F, 18);
}
