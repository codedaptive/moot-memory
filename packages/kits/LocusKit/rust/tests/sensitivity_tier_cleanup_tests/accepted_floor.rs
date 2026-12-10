//! The repair counts accepted rows outside the trust floor and rewrites
//! only the undeclared ones (ruling S-41).

use locus_kit::access_field_repair;
use locus_kit::tunnel::Tunnel;
use substrate_types::RowState;
use uuid::Uuid;
use super::support::{NOW_MS, adjective_at, repair_estate, file_drawer, file_fact, write_adjective, snapshot, adjective_of, assert_only_rewritten};

/// Ruling S-41. The repair counts each accepted drawer and fact whose trust
/// (bits 18-23) is outside 3..=5, and writes no row for that count. Trust 1 and
/// trust 6 are declared, so those rows are not written. Trust 7 is undeclared, so
/// the existing mapping writes those rows to 6, and the drawer and fact written
/// that way are then counted again on the next run, still accepted at trust 6.
/// Trust 4 is inside the floor and the active row is not accepted: neither is
/// counted, and neither is written.
#[test]
fn accepted_rows_outside_the_floor_are_counted_not_rewritten() {
    let f = repair_estate();
    let accepted = RowState::Accepted as i64;
    // The source of the two facts: active, declared, and never written by the repair.
    let source = file_drawer(&f, "Jacke works at Kohler.");
    // Each drawer is filed active, with the default access, and its adjective
    // is then written below the write gate, so the rows hold the state and
    // trust the test needs.
    let accepted_6 = file_drawer(&f, "Maya lives in Lyon, accepted at trust six.");
    let accepted_7 = file_drawer(&f, "Maya lives in Lyon, accepted at trust seven.");
    let accepted_1 = file_drawer(&f, "Maya lives in Lyon, accepted at trust one.");
    let accepted_4 = file_drawer(&f, "Maya lives in Lyon, accepted at trust four.");
    let active_6 = file_drawer(&f, "Maya lives in Lyon, active at trust six.");
    let accepted_3 = file_drawer(&f, "Maya lives in Lyon, accepted at trust three.");
    let accepted_5 = file_drawer(&f, "Maya lives in Lyon, accepted at trust five.");
    write_adjective(f.storage.as_ref(), "drawers", &accepted_3.id, adjective_at(accepted, 3));
    write_adjective(f.storage.as_ref(), "drawers", &accepted_5.id, adjective_at(accepted, 5));
    write_adjective(f.storage.as_ref(), "drawers", &accepted_6.id, adjective_at(accepted, 6));
    write_adjective(f.storage.as_ref(), "drawers", &accepted_7.id, adjective_at(accepted, 7));
    write_adjective(f.storage.as_ref(), "drawers", &accepted_1.id, adjective_at(accepted, 1));
    write_adjective(f.storage.as_ref(), "drawers", &accepted_4.id, adjective_at(accepted, 4));
    write_adjective(f.storage.as_ref(), "drawers", &active_6.id, adjective_at(0, 6));
    let fact_6 = Uuid::new_v4().to_string();
    let fact_7 = Uuid::new_v4().to_string();
    file_fact(&f, &fact_6, &source);
    file_fact(&f, &fact_7, &source);
    write_adjective(f.storage.as_ref(), "kg_facts", &fact_6, adjective_at(accepted, 6));
    write_adjective(f.storage.as_ref(), "kg_facts", &fact_7, adjective_at(accepted, 7));
    // A tunnel is filed active through the public verb, then written accepted at
    // trust 6. Trust 6 is declared, so the repair neither counts nor rewrites it.
    let tunnel_6 = Tunnel::new(Uuid::new_v4().to_string(), "w".into(), "r".into(), "w".into(), "r2".into(),
        "references".into(), "test-agent".into(), NOW_MS);
    f.estate.add_tunnel(&tunnel_6).expect("file tunnel");
    write_adjective(f.storage.as_ref(), "tunnels", &tunnel_6.id, adjective_at(accepted, 6));
    let drawers_before = snapshot(f.storage.as_ref(), "drawers");
    let facts_before = snapshot(f.storage.as_ref(), "kg_facts");
    let tunnels_before = snapshot(f.storage.as_ref(), "tunnels");

    let first = access_field_repair::backfill(f.storage.as_ref(), NOW_MS).expect("first run");
    // Counted: the accepted drawers at trust 1, 6 and 7, and the accepted facts
    // at trust 6 and 7. Trust 1 is declared, so it is not written or included in
    // forbidden_combinations. Trust 3, 4 and 5 are inside the floor, and active
    // rows are not accepted: none is counted. The tunnel is neither counted nor
    // written.
    assert_eq!(first.accepted_outside_floor_drawers, 3, "drawers accepted at trust 1, 6 and 7");
    assert_eq!(first.accepted_outside_floor_facts, 2, "facts accepted at trust 6 and 7");
    // Written: only the two trust-7 rows, which the declared mapping sets to
    // ambient 6. The repair's fileable check runs S-1, which refuses an accepted
    // row at trust 6, so both written rows are counted in forbidden_combinations.
    assert_eq!((first.drawers, first.kg_facts, first.tunnels), (1, 1, 0), "only the trust-7 rows are written");
    assert_eq!(first.forbidden_combinations, 2, "each written row is accepted at trust 6, which S-1 refuses");
    assert_eq!(first.total(), 2);

    let drawers_after = snapshot(f.storage.as_ref(), "drawers");
    let facts_after = snapshot(f.storage.as_ref(), "kg_facts");
    assert_eq!(adjective_of(&drawers_after[&accepted_7.id]), adjective_at(accepted, 6), "trust 7 becomes ambient, the state kept");
    assert_eq!(adjective_of(&facts_after[&fact_7]), adjective_at(accepted, 6), "trust 7 becomes ambient, the state kept");
    assert_only_rewritten(&drawers_before, &drawers_after, &[accepted_7.id.as_str()]);
    assert_only_rewritten(&facts_before, &facts_after, &[fact_7.as_str()]);
    assert_eq!(snapshot(f.storage.as_ref(), "tunnels"), tunnels_before, "the accepted tunnel at trust 6 is not rewritten");

    // The second run counts the same three drawers and two facts, since the
    // trust-7 rows now read 6 and trust 1 stays 1, and writes nothing.
    let second = access_field_repair::backfill(f.storage.as_ref(), NOW_MS).expect("second run");
    assert_eq!(second.accepted_outside_floor_drawers, 3, "drawers accepted at trust 1 and 6");
    assert_eq!(second.accepted_outside_floor_facts, 2, "facts accepted at trust 6");
    assert_eq!((second.drawers, second.kg_facts, second.tunnels), (0, 0, 0), "the second run writes no row");
    assert_eq!(second.forbidden_combinations, 0);
    assert_eq!(second.total(), 0);
    assert_eq!(snapshot(f.storage.as_ref(), "drawers"), drawers_after, "the second run leaves every drawer as it was");
    assert_eq!(snapshot(f.storage.as_ref(), "kg_facts"), facts_after, "the second run leaves every fact as it was");
    assert_eq!(snapshot(f.storage.as_ref(), "tunnels"), tunnels_before, "the second run leaves the tunnel as it was");
}
