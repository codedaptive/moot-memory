use locus_kit::drawer_store::DrawerStore;
use persistence_kit::TypedValue;
use substrate_types::hlc::HLC;
use substrate_types::RowState;

use crate::regrade_clock_fixture::{Fixture, NOW};

#[test]
fn seam_and_backfill_audit_events_share_the_store_clock() {
    let mut failed = Vec::new();
    for case in ["seam", "accepted_backfill", "erase", "arrival"] {
        let result = std::panic::catch_unwind(|| {
            let fixture = Fixture::new(case);
            let before = fixture.store.audit_events(None, 100).unwrap();
            assert!(fixture.rows("erasure_ledger").is_empty(), "{case}: ledger initially empty");
            let d1 = fixture.store.draw_audit_stamp(NOW).unwrap();
            fixture.run(case).unwrap();
            let d2 = fixture.store.draw_audit_stamp(if case == "erase" { d1.physical_time + 1 } else { NOW }).unwrap();
            let stamps = if case == "erase" {
                let ledger = fixture.rows("erasure_ledger");
                assert_eq!(ledger.len(), 1, "{case}: one ledger row");
                assert_eq!(ledger[0].get("drawer_id"), Some(&TypedValue::Text(fixture.source_id.clone())));
                match ledger[0].get("erased_hlc") {
                    Some(TypedValue::Hlc(stamp)) => vec![*stamp],
                    other => panic!("{case}: unreadable ledger stamp {other:?}"),
                }
            } else {
                let after = fixture.store.audit_events(None, 100).unwrap();
                let appended: Vec<_> = after.iter()
                    .filter(|event| !before.iter().any(|old| old.event_id == event.event_id))
                    .map(|event| event.hlc).collect();
                assert!(!appended.is_empty(), "{case}: no audit events appended");
                if case == "arrival" {
                    let fact = fixture.row("kg_facts", &fixture.arrival_id);
                    match fact.get("adjectiveBitmap") {
                        Some(TypedValue::Bitmap(bits)) | Some(TypedValue::Int(bits)) =>
                            assert_eq!(bits & 63, RowState::Contested as i64, "{case}: fact filed contested"),
                        other => panic!("{case}: unreadable fact bitmap {other:?}"),
                    }
                }
                appended
            };
            // The ledger stores HLCs in SQLite's packed 8-byte form.
            let (lower, upper) = if case == "erase" {
                (HLC::from_packed(d1.packed()), HLC::from_packed(d2.packed()))
            } else { (d1, d2) };
            for stamp in stamps {
                assert_eq!(stamp.node_id, lower.node_id, "{case}: stamp node");
                assert!(lower < stamp && stamp < upper, "{case}: stamp {stamp:?} not between {lower:?} and {upper:?}");
            }
        });
        if result.is_err() { failed.push(case); }
    }
    assert!(failed.is_empty(), "failed cases: {failed:?}");
}
