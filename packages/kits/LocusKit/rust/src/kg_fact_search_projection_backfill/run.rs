use super::*;

/// Run the backfill against `storage`.
///
/// Opening the storage applies the LocusKit schema ladder first — the
/// v19 → v20 hop adds the searchProjection columns to estates that predate
/// them.
///
/// `build_projection` given (subject, predicate, object) returns the
/// search-projection string. The caller injects
/// `FactSearchProjection::build` from fact-extraction-kit — injected
/// because locus-kit sits below fact-extraction-kit and must not depend on it.
///
/// `projection_version` is the version token that marks a row as already
/// projected. The caller injects `FactSearchProjection::VERSION` from
/// fact-extraction-kit — same layering rationale as above.
pub fn run(
    storage: &dyn Storage,
    build_projection: &dyn Fn(&str, &str, &str) -> String,
    projection_version: &str,
) -> Result<KGFactSearchProjectionBackfillReport, LocusKitError> {
    // Apply the schema ladder (the v19 → v20 addColumn hop on a pre-v20 estate)
    // before any row below is read or written.
    storage.open(&schema()).map_err(LocusKitError::Storage)?;
    let rows = storage.row_store();

    // Every fact, retired included: a retired fact's missing projection is
    // still a missing projection.
    let fact_rows = rows
        .query("kg_facts", None, &[], None, None)
        .map_err(LocusKitError::Storage)?;

    let mut report = KGFactSearchProjectionBackfillReport::default();
    for row in &fact_rows {
        // Idempotence: skip rows that already carry the current version.
        if text_value(row, "searchProjectionVersion") == projection_version {
            continue;
        }
        report.scanned += 1;

        let subject   = text_value(row, "subject");
        let predicate = text_value(row, "predicate");
        let object    = text_value(row, "object");
        let fact_id   = text_value(row, "id");

        // Build the projection with empty aliases — aliases are derived at
        // extraction time and are not stored anywhere; we cannot recover them.
        // Passing an empty list means the backfilled fact matches s/p/o tokens
        // but not alias synonyms.
        let projection = build_projection(&subject, &predicate, &object);

        let mut values: BTreeMap<String, TypedValue> = BTreeMap::new();
        values.insert("searchProjection".to_string(), TypedValue::Text(projection));
        values.insert(
            "searchProjectionVersion".to_string(),
            TypedValue::Text(projection_version.to_string()),
        );
        rows.update("kg_facts", values, &fact_id_predicate(&fact_id))
            .map_err(LocusKitError::Storage)?;
        report.updated += 1;
    }
    Ok(report)
}

/// Predicate selecting one kg_facts row by primary key.
fn fact_id_predicate(fact_id: &str) -> StoragePredicate {
    StoragePredicate::Eq(
        Column::new("kg_facts", "id"),
        TypedValue::Text(fact_id.to_string()),
    )
}

/// TEXT read-back tolerant of `Text`/`Uuid`, following the pattern in
/// kg_fact_identity_backfill/text_value.rs.
fn text_value(row: &StorageRow, name: &str) -> String {
    match row.get(name) {
        Some(TypedValue::Text(s)) => s.clone(),
        Some(TypedValue::Uuid(u)) => u.to_string(),
        _ => String::new(),
    }
}
