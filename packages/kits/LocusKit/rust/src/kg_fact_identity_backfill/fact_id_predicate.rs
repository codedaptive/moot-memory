use super::*;

/// Predicate selecting one kg_facts row by primary key.
pub(super) fn fact_id_predicate(fact_id: &str) -> StoragePredicate {
    StoragePredicate::Eq(
        Column::new("kg_facts", "id"),
        TypedValue::Text(fact_id.to_string()),
    )
}
