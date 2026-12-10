//! An undeclared state raw is not counted as accepted (ruling S-41).

use locus_kit::access_field_repair;
use super::support::{NOW_MS, adjective_at, repair_estate, file_drawer, write_adjective, snapshot};

/// Ruling S-41. The state is read through the declared-state rule, so a state
/// raw that no `RowState` names is not accepted, and is not counted, even at a
/// trust outside the floor. Raws 7 and 35 share the low two bits of Accepted
/// (3), so a reader that masked only those bits would count them. Raw 20 is in
/// the gap 20-31 that names no state.
#[test]
fn an_undeclared_state_is_not_counted_as_accepted() {
    let f = repair_estate();
    for raw in [7i64, 20, 35] {
        let drawer = file_drawer(&f, &format!("Undeclared state {raw}."));
        // Trust 6 and declared access: the repair has no reason to write this row.
        write_adjective(f.storage.as_ref(), "drawers", &drawer.id, adjective_at(raw, 6));
    }
    let before = snapshot(f.storage.as_ref(), "drawers");

    let counts = access_field_repair::backfill(f.storage.as_ref(), NOW_MS).expect("run");
    assert_eq!(counts.accepted_outside_floor_drawers, 0, "no undeclared state is counted as accepted");
    assert_eq!(counts.accepted_outside_floor_facts, 0, "no undeclared state is counted as accepted");
    assert_eq!(counts.total(), 0, "and no such row is written");
    assert_eq!(snapshot(f.storage.as_ref(), "drawers"), before, "every drawer is as it was");
}
