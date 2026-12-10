//! Recall-rating ledger table, row encoding and decoding.
use super::*;

/// Make sure the `recall_ratings` ledger exists before it is written.
/// Populated estates receive the table from the 1.8 → 1.9 estate-format
/// capsule; a fresh estate is stamped at the current format without running
/// that capsule, so the store declares the same table on the first write.
/// `migrate` is a no-op once the table exists. Only `upsert_recall_ratings`
/// calls this: a read never creates the table (see `recall_ratings`).
pub(super) fn ensure_recall_ratings_table(storage: &dyn Storage) -> Result<(), LocusKitError> {
    storage
        .migrate(&crate::recall_rating::recall_ratings_schema())
        .map_err(LocusKitError::Storage)
}

pub(super) fn recall_rating_values(
    rating: &crate::recall_rating::RecallRating,
) -> BTreeMap<String, TypedValue> {
    let mut m = BTreeMap::new();
    m.insert("drawer_id".to_string(), TypedValue::Text(rating.drawer_id.clone()));
    m.insert("rating".to_string(), TypedValue::Float(rating.rating));
    m.insert("contests".to_string(), TypedValue::Int(rating.contests));
    // updated_at is stored as TEXT ISO8601 per the fleet rule; the struct
    // already carries the string, so no conversion happens here.
    m.insert("updated_at".to_string(), TypedValue::Text(rating.updated_at.clone()));
    m
}

pub(super) fn recall_rating_from_row(row: &StorageRow) -> crate::recall_rating::RecallRating {
    crate::recall_rating::RecallRating {
        drawer_id: string_value_of(row.get("drawer_id")),
        rating: opt_float_value_of(row.get("rating")).unwrap_or(0.0),
        contests: i64_value_of(row.get("contests")),
        updated_at: recalled_at_string(row.get("updated_at")),
    }
}
