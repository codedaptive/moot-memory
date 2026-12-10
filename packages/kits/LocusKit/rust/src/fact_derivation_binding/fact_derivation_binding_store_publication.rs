use super::*;

impl FactDerivationBindingStore {
    pub fn publish(context: &FactDerivationPublicationContext, facts: &[KGFact],
        source: &FactDerivationSourceGuard, rows: &dyn RowStore) -> Result<(), LocusKitError> {
        if source.content_kind != context.expected_content_kind { return Err(LocusKitError::InvalidContent("source context changed".into())); }
        let digest = raw_digest(source.content.as_bytes());
        for fact in facts {
            if fact.source_drawer_id != source.source_id || fact.source_digest != digest
                || context.result_id.is_empty() || context.source_revision_digest.is_empty() || context.work_key_digest.is_empty() {
                return Err(LocusKitError::InvalidContent("source revision changed".into()));
            }
            rows.upsert("fact_derivation_bindings", std::collections::BTreeMap::from([
                ("id".into(),TypedValue::Text(fact.id.clone())),
                ("result_id".into(),TypedValue::Text(context.result_id.clone())),
                ("source_revision_digest".into(),TypedValue::Text(context.source_revision_digest.clone())),
                ("work_key_digest".into(),TypedValue::Text(context.work_key_digest.clone())),
                ("content_kind".into(),TypedValue::Int(context.expected_content_kind)),
            ]), &["id".into()]).map_err(LocusKitError::Storage)?;
            let marked = rows.update("kg_facts", std::collections::BTreeMap::from([
                ("derivation_result_id".into(), TypedValue::Text(context.result_id.clone()))]),
                &StoragePredicate::Eq(Column::new("kg_facts","id"),TypedValue::Text(fact.id.clone())))
                .map_err(LocusKitError::Storage)?;
            if marked != 1 { return Err(LocusKitError::InvalidContent("missing published fact".into())); }
        }
        Ok(())
    }

    /// Keeps facts whose binding, persisted marker, source and acceptance agree.
    ///
    /// Snapshots the installed acceptance source once for the operation. With a
    /// source, probe branch three and the pointer come from it and LocusKit reads
    /// neither GLK table nor the `GLKEstateFormat` ledger. With none, the filter
    /// reads GLK format and acceptance data directly when needed. Source errors
    /// propagate unchanged.
    pub fn filter_accepted_fact_derivations(storage: &dyn Storage, store: &dyn DrawerStore,
        facts: Vec<KGFact>) -> Result<Vec<KGFact>, LocusKitError> {
        let source = store.fact_derivation_acceptance_source();
        Self::filter_accepted_fact_derivations_with_acceptance_source(storage, store, source.as_deref(), facts)
    }

    /// Filters with the operation's single source snapshot. When present, it
    /// answers probe branch three and the pointer without GLK reads; otherwise
    /// the filter reads GLK format and acceptance data directly when needed.
    pub(crate) fn filter_accepted_fact_derivations_with_acceptance_source(storage: &dyn Storage,
        store: &dyn DrawerStore, acceptance_source: Option<&dyn FactDerivationAcceptanceSource>,
        facts: Vec<KGFact>) -> Result<Vec<KGFact>, LocusKitError> {
        if facts.is_empty() || !Self::has_protocol_schema_with_acceptance_source(storage, acceptance_source)? { return Ok(facts); }
        let rows = storage.row_store();
        let mut visible = Vec::new();
        for fact in facts {
            let fact_rows = rows.query("kg_facts",
                Some(&StoragePredicate::Eq(Column::new("kg_facts","id"),TypedValue::Text(fact.id.clone()))),
                &[],Some(1),None).map_err(LocusKitError::Storage)?;
            let Some(persisted) = fact_rows.first() else { continue; };
            let marker = persisted.get("derivation_result_id");
            let binding = rows.query("fact_derivation_bindings",
                Some(&StoragePredicate::Eq(Column::new("fact_derivation_bindings","id"),TypedValue::Text(fact.id.clone()))),
                &[],Some(1),None).map_err(LocusKitError::Storage)?;
            let Some(binding) = binding.first() else {
                if matches!(marker,None|Some(TypedValue::Null)) { visible.push(fact); }
                continue;
            };
            let (Some(TypedValue::Text(result_id)),Some(TypedValue::Text(work_digest)),
                Some(TypedValue::Text(source_digest)),Some(TypedValue::Int(content_kind))) =
                (binding.get("result_id"),binding.get("work_key_digest"),
                    binding.get("source_revision_digest"),binding.get("content_kind")) else { continue; };
            if !matches!(marker,None|Some(TypedValue::Null)) && marker != Some(&TypedValue::Text(result_id.clone())) { continue; }
            let Some(source) = store.get_drawer(&fact.source_drawer_id)? else { continue; };
            if !source.is_fact_extraction_source()
                || source.content_kind().raw_value() != *content_kind
                || fact.source_digest != raw_digest(source.content.as_bytes()) { continue; }
            if let Some(acceptance_source) = acceptance_source {
                if acceptance_source.acceptance_pointer(work_digest)?.is_some_and(|pointer|
                    pointer.result_id == *result_id && pointer.source_revision_digest == *source_digest) {
                    visible.push(fact);
                }
                continue;
            }
            let pointer = rows.query("derivation_acceptance",
                Some(&StoragePredicate::Eq(Column::new("derivation_acceptance","work_key_digest"),TypedValue::Text(work_digest.clone()))),
                &[],Some(1),None).map_err(LocusKitError::Storage)?;
            let Some(pointer) = pointer.first() else { continue; };
            if pointer.get("result_id") == Some(&TypedValue::Text(result_id.clone()))
                && pointer.get("source_revision_digest") == Some(&TypedValue::Text(source_digest.clone())) {
                visible.push(fact);
            }
        }
        Ok(visible)
    }
}

fn raw_digest(bytes: &[u8]) -> String {
    substrate_kernel::sha256::hash(bytes).iter().map(|b|format!("{b:02x}")).collect()
}
