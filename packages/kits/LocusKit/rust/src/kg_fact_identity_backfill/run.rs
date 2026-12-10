use super::*;

/// Run the backfill against `storage`.
///
/// Opening the storage applies the LocusKit schema ladder first — the
/// v10 → v19 hop adds the three identity columns to estates that predate
/// them, which is why this routes through the substrate open path and
/// never raw SQLite.
///
/// `resolve_foreign_key` maps a candidate stable source key to the
/// lineage id a palace import would have minted for it. The caller
/// injects VaultKit's `DrawerMapping::lineage_id_for_stable_source_key`
/// — injected because LocusKit sits below VaultKit and must not import
/// it.
pub fn run(
    storage: &dyn Storage,
    resolve_foreign_key: &dyn Fn(&str) -> Uuid,
) -> Result<KGFactIdentityBackfillReport, LocusKitError> {
    // Apply the schema ladder (the v10 → v19 hop's AddColumn on an estate written
    // before the identity columns) before any row below is read or written.
    storage.open(&schema()).map_err(LocusKitError::Storage)?;
    let rows = storage.row_store();

    // Evidence 1 — the drawers table, ALL lifecycle states. A withdrawn
    // drawer's id is still a genuine local drawer id; no state predicate
    // belongs here.
    let drawer_rows = rows
        .query("drawers", None, &[], None, None)
        .map_err(LocusKitError::Storage)?;
    let mut drawer_candidates: HashMap<String, Vec<StorageRow>> = HashMap::new();
    let mut lineage_set: HashSet<Uuid> = HashSet::new();
    for row in drawer_rows {
        let id = crate::id_binding::storage_id_text(row.get("id")).unwrap_or_default();
        if let Ok(lineage) = Uuid::parse_str(&text_value(&row, "lineageID")) {
            lineage_set.insert(lineage);
        }
        if !id.is_empty() {
            // Keep physical copies separate so inheritance follows the source
            // spelling the fact names, not the backend's row enumeration order.
            drawer_candidates.entry(crate::id_binding::id_key(&id)).or_default().push(row);
        }
    }

    // Evidence 2 — every fact, retired included: a retired fact's
    // misfiled identity is still a misfiled identity.
    let fact_rows = rows
        .query("kg_facts", None, &[], None, None)
        .map_err(LocusKitError::Storage)?;

    // Evidence 3 — triple ids. The importer files temporal-validity
    // siblings with `subject = <triple id>` and `predicate =
    // "temporal:…"`; nothing else ever writes a `temporal:` subject.
    let temporal_subjects: HashSet<String> = fact_rows
        .iter()
        .filter(|r| text_value(r, "predicate").starts_with("temporal:"))
        .map(|r| text_value(r, "subject"))
        .collect();

    let mut report = KGFactIdentityBackfillReport::default();
    for row in &fact_rows {
        let value = crate::id_binding::storage_id_text(row.get("sourceDrawerID")).unwrap_or_default();
        if value.is_empty() {
            continue;
        }
        report.scanned += 1;

        // Evaluate ALL FOUR rules; act only on exactly one match.
        let source = drawer_candidates.get(&crate::id_binding::id_key(&value))
            .and_then(|candidates| crate::id_binding::preferred_row(candidates, "id", &value));
        let is_local_drawer = source.is_some();
        let is_host_identity = KNOWN_HOST_IDENTITIES.contains(&value.as_str());
        let is_foreign_key = lineage_set.contains(&resolve_foreign_key(&value));
        let is_triple_id = temporal_subjects.contains(&value);
        let matches = [is_local_drawer, is_host_identity, is_foreign_key, is_triple_id]
            .iter()
            .filter(|m| **m)
            .count();
        if matches != 1 {
            report.unclassified += 1;
            continue;
        }

        let fact_id = text_value(row, "id");
        if let Some(source) = source {
            // Class A: correct where it is. Retro-apply the identity-column
            // inheritance ONLY to the pre-identity-column verb-default shape (both
            // bitmaps zero). Nonzero bitmaps carry real state (retired, elevated, …)
            // and are never clobbered.
            report.local_drawer_ids += 1;
            let drawer_adj = bitmap_value(source, "adjectiveBitmap");
            let drawer_prov = bitmap_value(source, "provenance");
            let fact_adj = bitmap_value(row, "adjectiveBitmap");
            let fact_prov = bitmap_value(row, "provenanceBitmap");
            if fact_adj == 0 && fact_prov == 0 && (drawer_adj != 0 || drawer_prov != 0) {
                let mut values: BTreeMap<String, TypedValue> = BTreeMap::new();
                values.insert("adjectiveBitmap".to_string(), TypedValue::Bitmap(drawer_adj));
                values.insert("provenanceBitmap".to_string(), TypedValue::Bitmap(drawer_prov));
                rows.update("kg_facts", values, &fact_id_predicate(&fact_id))
                    .map_err(LocusKitError::Storage)?;
                report.inheritance_applied += 1;
            }
            continue;
        }

        // Classes B/C/D move the value. The target must be empty: no
        // writer ever produced a row with both `sourceDrawerID` and an
        // identity column populated, so an occupied target means
        // evidence this rule set does not cover — leave it.
        let target_column = if is_host_identity {
            if !text_value(row, "addedBy").is_empty() {
                report.unclassified += 1;
                continue;
            }
            report.host_identities += 1;
            "addedBy"
        } else if is_foreign_key {
            if !text_value(row, "foreignSourceKey").is_empty() {
                report.unclassified += 1;
                continue;
            }
            report.foreign_palace_keys += 1;
            "foreignSourceKey"
        } else {
            if !text_value(row, "foreignRecordID").is_empty() {
                report.unclassified += 1;
                continue;
            }
            report.triple_ids += 1;
            "foreignRecordID"
        };
        // One UPDATE per row: target set and `sourceDrawerID` cleared
        // together, so the row is never in a half-moved state and a
        // re-run never sees it again.
        let mut values: BTreeMap<String, TypedValue> = BTreeMap::new();
        values.insert(target_column.to_string(), TypedValue::Text(value.clone()));
        values.insert("sourceDrawerID".to_string(), TypedValue::Text(String::new()));
        rows.update("kg_facts", values, &fact_id_predicate(&fact_id))
            .map_err(LocusKitError::Storage)?;
    }
    Ok(report)
}
