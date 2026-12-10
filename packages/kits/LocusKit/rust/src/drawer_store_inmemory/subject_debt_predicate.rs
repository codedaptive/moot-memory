//! `subject_debt_predicate`.
use super::*;

/// The subject-debt predicate, optionally widened by regeneration tiers:
/// subject NULL, or produced under one of `pipelines` (the tiers BELOW the
/// requesting producer on the trust ladder — the Apple rider lists the
/// deterministic tiers and never ai-v1, so the filing AI outranks the fallback
/// model STRUCTURALLY).
pub(super) fn subject_debt_predicate(pipelines: &[String], refused_by: Option<&str>) -> StoragePredicate {
    // A NULL subject is debt unless the requesting producer has refused the
    // row: then `subject_pipeline_version` carries that producer's refusal
    // marker and the row leaves this producer's lane for good. A content
    // guardrail refusal is deterministic, so retrying it would pin the lane
    // on one drawer. Another producer's marker keeps the row as debt for
    // this one.
    let null_subject = match refused_by {
        Some(pipeline) => StoragePredicate::And(vec![
            StoragePredicate::IsNull(Column::new(T_DRAWERS, "subject")),
            StoragePredicate::Or(vec![
                StoragePredicate::IsNull(Column::new(T_DRAWERS, "subject_pipeline_version")),
                StoragePredicate::Neq(
                    Column::new(T_DRAWERS, "subject_pipeline_version"),
                    TypedValue::Text(crate::drawer_store::subject_refused_marker(pipeline)),
                ),
            ]),
        ]),
        None => StoragePredicate::IsNull(Column::new(T_DRAWERS, "subject")),
    };
    let mut subject_clauses: Vec<StoragePredicate> = vec![null_subject];
    for pipeline in pipelines {
        subject_clauses.push(StoragePredicate::Eq(
            Column::new(T_DRAWERS, "subject_pipeline_version"),
            TypedValue::Text(pipeline.clone()),
        ));
    }
    StoragePredicate::And(vec![
        StoragePredicate::IsNull(Column::new(T_DRAWERS, "tombstonedAt")),
        StoragePredicate::Neq(
            Column::new(T_DRAWERS, "content"),
            TypedValue::Text(String::new()),
        ),
        StoragePredicate::Or(subject_clauses),
    ])
}
