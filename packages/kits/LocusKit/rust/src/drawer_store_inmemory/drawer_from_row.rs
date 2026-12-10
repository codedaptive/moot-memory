//! Drawer row decoding.
use super::*;

/// Decode a `drawers` row into a `Drawer`.
///
/// Returns `Err(LocusKitError::CorruptStoredValue)` when the stored
/// `lineageID` TEXT is non-empty but cannot be parsed as a UUID.
/// An empty-string `lineageID` is the intentional "unset" sentinel —
/// it becomes the drawer's own row key
/// (`persistence_kit::row_key_derivation::deterministic_row_key`: the id
/// itself when it is a UUID, else a SHA-256-derived UUID), so unset rows
/// never collapse onto one lineage and every read of a row decodes the same
/// lineage: the content fingerprint hashes it, so a per-read value would
/// change the fingerprint on every recompute. A row with neither an id nor
/// a lineage has nothing to derive one from and is corrupt
/// (`CorruptStoredValue` on `id`). A non-empty unparseable string is corruption:
/// manufacturing a new random UUID would fabricate a lineage that
/// never existed, silently misleading federation routing and
/// Bradley-Terry reward matching.
///
/// `filed_at` and other Timestamp columns are declared
/// `ColumnType::Timestamp` in the schema; PersistenceKit's
/// `read_value` already throws `StorageError::CorruptStoredValue`
/// there before the row reaches this function.
///
/// `pub(crate)` so the upgrade's [`crate::access_field_repair`] (a repaired
/// drawer) and [`crate::drawer_fingerprint_refresh`] (every stale drawer)
/// refresh `content_fingerprint` from the same decode.
pub(crate) fn drawer_from_row(row: &StorageRow) -> Result<Drawer, LocusKitError> {
    let raw_lineage = string_value_of(row.get("lineageID"));
    let lineage_id = if raw_lineage.is_empty() {
        let id = string_value_of(row.get("id"));
        if id.is_empty() {
            return Err(LocusKitError::CorruptStoredValue {
                table: "drawers".to_string(),
                column: "id".to_string(),
                stored_text: String::new(),
            });
        }
        persistence_kit::row_key_derivation::deterministic_row_key(&id)
    } else {
        // Only UUID text (36 bytes, hyphenated; LOCUSKIT_SPEC B-7c) is a
        // lineage; a simple, braced or urn form is corrupt.
        persistence_kit::row_key_derivation::parse_uuid_text(&raw_lineage).ok_or_else(|| LocusKitError::CorruptStoredValue {
            table: "drawers".to_string(),
            column: "lineageID".to_string(),
            stored_text: raw_lineage.clone(),
        })?
    };
    let filed_at = i64_value_of(row.get("filedAt"));
    Ok(Drawer {
        id: string_value_of(row.get("id")),
        lineage_id,
        content: string_value_of(row.get("content")),
        parent_node_id: string_value_of(row.get("parent_node_id")),
        source_file: opt_string_value_of(row.get("sourceFile")),
        chunk_index: opt_int_value_of(row.get("chunkIndex")),
        added_by: string_value_of(row.get("addedBy")),
        filed_at,
        // The column is NOT NULL: a row without an event time is a
        // corrupt row, never one the reader repairs.
        event_time: opt_int_value_of(row.get("eventTime")).ok_or_else(|| {
            LocusKitError::CorruptStoredValue {
                table: "drawers".to_string(),
                column: "eventTime".to_string(),
                stored_text: String::new(),
            }
        })?,
        embedding_model_id: string_value_of(row.get("embeddingModelID")),
        tombstoned_at: opt_int_value_of(row.get("tombstonedAt")),
        removed_by_batch: opt_string_value_of(row.get("removedByBatch")),
        provenance: i64_value_of(row.get("provenance")),
        adjective_bitmap: i64_value_of(row.get("adjectiveBitmap")),
        operational_bitmap: i64_value_of(row.get("operationalBitmap")),
        udc_code: string_value_of(row.get("udcCode")),
        udc_facets: opt_string_value_of(row.get("udcFacets")),
        wikidata_qid: opt_string_value_of(row.get("wikidataQID")),
        wikidata_qids_secondary: opt_string_value_of(row.get("wikidataQidsSecondary")),
        // SSC facts: NULL on any row the enrichment stage has not written yet
        // (or since the last content write); decodes to None.
        ssc_facts: opt_string_value_of(row.get("ssc_facts")),
        // Subject trio. NULL on any row not yet subjected;
        // decodes to None — the backfill-eligibility signal.
        subject: opt_string_value_of(row.get("subject")),
        subject_pipeline_version: opt_string_value_of(row.get("subject_pipeline_version")),
        subject_at: opt_int_value_of(row.get("subject_at")),
    })
}
