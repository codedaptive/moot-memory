use super::support::*;

#[test]
fn mutate_correct_sensitivity_updates_bits_6_to_11() {
    use substrate_kernel::bit_field;
    use crate::adjectives::AdjectiveSensitivity;
    let estate = make_estate();
    let drawer = basic_capture(&estate, "sensitivity target", "study");
    // Default sensitivity: Normal (raw 0).
    let initial_sens = AdjectiveSensitivity::from_raw(
        bit_field::extract_field(drawer.adjective_bitmap, 6, 6)
    );
    assert_eq!(initial_sens, AdjectiveSensitivity::Normal);

    estate
        .mutate(
            &drawer.id,
            MutationKind::CorrectSensitivity(AdjectiveSensitivity::Elevated),
            None,
        )
        .unwrap();

    let after = estate.store.get_drawer(&drawer.id).unwrap().unwrap();
    let sens = AdjectiveSensitivity::from_raw(
        bit_field::extract_field(after.adjective_bitmap, 6, 6)
    );
    assert_eq!(sens, AdjectiveSensitivity::Elevated, "sensitivity should be Elevated");
    // State must be unchanged.
    assert_eq!(State::from_raw(after.adjective_bitmap & 0x3F), State::Active);
}

#[test]
fn mutate_correct_trust_updates_bits_18_to_23() {
    use substrate_kernel::bit_field;
    let estate = make_estate();
    let drawer = basic_capture(&estate, "trust target", "study");
    // Default trust: Verbatim (raw 0).
    let initial_trust = Trust::from_raw(
        bit_field::extract_field(drawer.adjective_bitmap, 18, 6)
    );
    assert_eq!(initial_trust, Trust::Verbatim);

    estate
        .mutate(&drawer.id, MutationKind::CorrectTrust(Trust::Derived), None)
        .unwrap();

    let after = estate.store.get_drawer(&drawer.id).unwrap().unwrap();
    let trust = Trust::from_raw(
        bit_field::extract_field(after.adjective_bitmap, 18, 6)
    );
    assert_eq!(trust, Trust::Derived, "trust should be Derived");
    // State must be unchanged.
    assert_eq!(State::from_raw(after.adjective_bitmap & 0x3F), State::Active);
}

#[test]
fn mutate_correct_sensitivity_and_trust_are_independent() {
    use substrate_kernel::bit_field;
    use crate::adjectives::AdjectiveSensitivity;
    let estate = make_estate();
    let drawer = basic_capture(&estate, "independence target", "r");

    estate
        .mutate(
            &drawer.id,
            MutationKind::CorrectSensitivity(AdjectiveSensitivity::Restricted),
            None,
        )
        .unwrap();
    estate
        .mutate(&drawer.id, MutationKind::CorrectTrust(Trust::Imported), None)
        .unwrap();

    let after = estate.store.get_drawer(&drawer.id).unwrap().unwrap();
    let sens = AdjectiveSensitivity::from_raw(
        bit_field::extract_field(after.adjective_bitmap, 6, 6)
    );
    let trust = Trust::from_raw(
        bit_field::extract_field(after.adjective_bitmap, 18, 6)
    );
    assert_eq!(sens, AdjectiveSensitivity::Restricted, "sensitivity must be Restricted");
    assert_eq!(trust, Trust::Imported, "trust must be Imported");
    assert_eq!(State::from_raw(after.adjective_bitmap & 0x3F), State::Active);
}

#[test]
fn mutate_correct_exportability_public_updates_bits_12_to_17() {
    use substrate_kernel::bit_field;
    use crate::adjectives::AdjectiveExportability;
    let estate = make_estate();
    let drawer = basic_capture(&estate, "exportability target", "study");
    // Default exportability: Private (raw 0) — privacy-preserving default.
    let initial_exp = AdjectiveExportability::from_raw(
        bit_field::extract_field(drawer.adjective_bitmap, 12, 6)
    );
    assert_eq!(initial_exp, AdjectiveExportability::Private);

    estate
        .mutate(
            &drawer.id,
            MutationKind::CorrectExportability(AdjectiveExportability::Public),
            None,
        )
        .unwrap();

    let after = estate.store.get_drawer(&drawer.id).unwrap().unwrap();
    let exp = AdjectiveExportability::from_raw(
        bit_field::extract_field(after.adjective_bitmap, 12, 6)
    );
    assert_eq!(exp, AdjectiveExportability::Public, "exportability should be Public");
    // State must be unchanged.
    assert_eq!(State::from_raw(after.adjective_bitmap & 0x3F), State::Active);
}

#[test]
fn mutate_correct_exportability_private_lowers_from_public() {
    use substrate_kernel::bit_field;
    use crate::adjectives::AdjectiveExportability;
    let estate = make_estate();
    let drawer = basic_capture(&estate, "re-lower test", "study");

    // Raise to Public first.
    estate
        .mutate(
            &drawer.id,
            MutationKind::CorrectExportability(AdjectiveExportability::Public),
            None,
        )
        .unwrap();
    let raised = estate.store.get_drawer(&drawer.id).unwrap().unwrap();
    assert_eq!(
        AdjectiveExportability::from_raw(bit_field::extract_field(raised.adjective_bitmap, 12, 6)),
        AdjectiveExportability::Public
    );

    // Lower back to Private.
    estate
        .mutate(
            &drawer.id,
            MutationKind::CorrectExportability(AdjectiveExportability::Private),
            None,
        )
        .unwrap();

    let after = estate.store.get_drawer(&drawer.id).unwrap().unwrap();
    let exp = AdjectiveExportability::from_raw(
        bit_field::extract_field(after.adjective_bitmap, 12, 6)
    );
    assert_eq!(exp, AdjectiveExportability::Private, "exportability should be lowered to Private");
}

#[test]
fn mutate_correct_exportability_does_not_disturb_sensitivity_or_trust() {
    use substrate_kernel::bit_field;
    use crate::adjectives::{AdjectiveExportability, AdjectiveSensitivity};
    let estate = make_estate();
    let drawer = basic_capture(&estate, "independence target", "r");

    // Stage non-default values on the other two adjective axes.
    estate
        .mutate(
            &drawer.id,
            MutationKind::CorrectSensitivity(AdjectiveSensitivity::Restricted),
            None,
        )
        .unwrap();
    estate
        .mutate(&drawer.id, MutationKind::CorrectTrust(Trust::Canonical), None)
        .unwrap();

    // Mutate exportability — the other axes must survive unchanged.
    estate
        .mutate(
            &drawer.id,
            MutationKind::CorrectExportability(AdjectiveExportability::Public),
            None,
        )
        .unwrap();

    let after = estate.store.get_drawer(&drawer.id).unwrap().unwrap();
    let exp = AdjectiveExportability::from_raw(
        bit_field::extract_field(after.adjective_bitmap, 12, 6)
    );
    let sens = AdjectiveSensitivity::from_raw(
        bit_field::extract_field(after.adjective_bitmap, 6, 6)
    );
    let trust = Trust::from_raw(
        bit_field::extract_field(after.adjective_bitmap, 18, 6)
    );
    assert_eq!(exp, AdjectiveExportability::Public, "exportability must be Public");
    assert_eq!(sens, AdjectiveSensitivity::Restricted, "sensitivity must be unchanged");
    assert_eq!(trust, Trust::Canonical, "trust must be unchanged");
    assert_eq!(State::from_raw(after.adjective_bitmap & 0x3F), State::Active);
}

#[test]
fn mutate_correct_exportability_writes_audit_row() {
    use crate::adjectives::AdjectiveExportability;
    let estate = make_estate();
    let drawer = basic_capture(&estate, "audit row test", "r");
    // Count audit rows via the DrawerStore trait method used elsewhere in these tests.
    let before = estate.store.audit_events_for_row(&drawer.id).unwrap().len();

    estate
        .mutate(
            &drawer.id,
            MutationKind::CorrectExportability(AdjectiveExportability::Public),
            None,
        )
        .unwrap();

    let after = estate.store.audit_events_for_row(&drawer.id).unwrap().len();
    assert_eq!(after, before + 1, "correctExportability must append exactly one audit row");
}
