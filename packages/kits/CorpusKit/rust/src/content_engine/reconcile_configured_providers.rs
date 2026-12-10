// One function of 168 lines; it stays whole under the small-files conversion's no-logic-change rule.

use super::*;

impl CorpusContentEngine {
    /// Provider reconciliation. Provider additions train and
    /// coverage-backfill through the ordinary engine; removals release the
    /// Corpus claim and delete only vectors with no retained claimant plus the
    /// retired provider's basis/count/coverage residue. This is runtime index
    /// maintenance, not a historical estate migration. Every call first runs the
    /// release sweep for tombstones whose vector rows a shared family kept. A
    /// lane-1 claim released on a populated estate is not re-created, and the
    /// coverage backfill writes float rows only for the desired set (see
    /// `CLAIMED_LANES`).
    pub fn reconcile_configured_providers(&self, now_millis: i64) -> CorpusKitResult<()> {
        // The sweep runs before the early return below, so every open pays for
        // it: one bitmask read when no tombstone is owed.
        self.release_retained_shared_rows()?;
        let existing: BTreeSet<_> = self
            .claims
            .claims(CLAIMS_CONSUMER)
            .map_err(|error| CorpusKitError::StoreUnavailable(format!("{error:?}")))?
            .into_iter()
            .collect();
        let slot_providers = self.slot_providers();
        let desired = self.desired_claims(&slot_providers, &existing)?;
        if existing == desired
            && self.provider_configuration_store.generation_token()?
                == Some(self.provider_generation_token())
        {
            return Ok(());
        }
        for key in &desired {
            self.claims
                .register_claim(CLAIMS_CONSUMER, key, now_millis)
                .map_err(|e| CorpusKitError::StoreUnavailable(format!("{e:?}")))?;
        }
        let stale: Vec<_> = existing
            .into_iter()
            .filter(|key| !desired.contains(key))
            .collect();
        let mut retired: BTreeSet<(String, String)> = BTreeSet::new();
        for key in stale {
            // Scoped stores and the legacy-to-wing elevator are GLK-owned.
            if key.model_id == "lsa-v1" || ["lsa-v1/", "ppmi-v1/", "nmf-v1/"].iter().any(|p| key.model_id.starts_with(p)) { continue; }
            let others: Vec<_> = self
                .claims
                .claimants(&key)
                .map_err(|error| CorpusKitError::StoreUnavailable(format!("{error:?}")))?
                .into_iter()
                .filter(|consumer| consumer != CLAIMS_CONSUMER)
                .collect();
            self.claims
                .release_claim(CLAIMS_CONSUMER, &key)
                .map_err(|error| CorpusKitError::StoreUnavailable(format!("{error:?}")))?;
            if others.is_empty() {
                let predicate = StoragePredicate::all(vec![
                    StoragePredicate::Eq(
                        Column::new("vectors", "model_id"),
                        TypedValue::Text(key.model_id.clone()),
                    ),
                    StoragePredicate::Eq(
                        Column::new("vectors", "vector_index"),
                        TypedValue::Int(key.vector_index as i64),
                    ),
                ]);
                let rows = self
                    .storage
                    .row_store()
                    .query("vectors", Some(&predicate), &[], None, None)
                    .map_err(|error| CorpusKitError::StoreUnavailable(format!("{error:?}")))?;
                let exact: Vec<_> = rows
                    .iter()
                    .filter_map(|row| match (row.get("model_version"), row.get("item_id")) {
                        (Some(TypedValue::Text(version)), Some(TypedValue::Text(item_id)))
                            if version == &key.model_version =>
                        {
                            Some(VectorExactKey::new(
                                item_id.clone(),
                                key.vector_index,
                                key.model_id.clone(),
                            ))
                        }
                        _ => None,
                    })
                    .collect();
                self.vector_store
                    .delete_vectors(&exact)
                    .map_err(|error| CorpusKitError::StoreUnavailable(format!("{error:?}")))?;
            }
            retired.insert((key.model_id, key.model_version));
        }

        // A provider whose persisted basis or counts row names a (model_id,
        // model_version) no slot carries any more is retired even when it held
        // no representation claim: a non-default attached slot writes no
        // vector row in the default build (the engram row is the default
        // slot's, the whole-record float row is the sidecar's), so the claims
        // diff alone cannot see it leave.
        let desired_providers: BTreeSet<(String, String)> =
            slot_providers.iter().cloned().collect();
        for table in ["corpus_provider_basis", "corpus_provider_counts"] {
            let persisted = self
                .storage
                .row_store()
                .query_projected(table, &["model_id", "model_version"], None, &[], None, None)
                .map_err(|error| CorpusKitError::StoreUnavailable(format!("{error:?}")))?;
            for row in &persisted {
                if let (Some(TypedValue::Text(model_id)), Some(TypedValue::Text(model_version))) =
                    (row.get("model_id"), row.get("model_version"))
                {
                    if model_id == "lsa-v1" || ["lsa-v1/", "ppmi-v1/", "nmf-v1/"].iter().any(|p| model_id.starts_with(p)) { continue; }
                    let key = (model_id.clone(), model_version.clone());
                    if !desired_providers.contains(&key) {
                        retired.insert(key);
                    }
                }
            }
        }

        let desired_model_ids: BTreeSet<String> =
            slot_providers.into_iter().map(|(model_id, _)| model_id).collect();
        for (model_id, model_version) in retired {
            for table in [
                "corpus_provider_basis",
                "corpus_provider_counts",
                "corpus_provider_count_references",
            ] {
                self.storage
                    .row_store()
                    .delete(
                        table,
                        &StoragePredicate::all(vec![
                            StoragePredicate::Eq(
                                Column::new(table, "model_id"),
                                TypedValue::Text(model_id.clone()),
                            ),
                            StoragePredicate::Eq(
                                Column::new(table, "model_version"),
                                TypedValue::Text(model_version.clone()),
                            ),
                        ]),
                    )
                    .map_err(|error| CorpusKitError::StoreUnavailable(format!("{error:?}")))?;
            }
            if !desired_model_ids.contains(&model_id) {
                self.storage
                    .row_store()
                    .delete(
                        "corpus_provider_coverage",
                        &StoragePredicate::Eq(
                            Column::new("corpus_provider_coverage", "model_id"),
                            TypedValue::Text(model_id),
                        ),
                    )
                    .map_err(|error| CorpusKitError::StoreUnavailable(format!("{error:?}")))?;
            }
        }

        self.train_trainable_slots(now_millis, false)?;
        self.vector_store
            .begin_deferred_index()
            .map_err(|error| CorpusKitError::StoreUnavailable(format!("{error:?}")))?;
        self.backfill_coverage(now_millis, 500, Some(&desired))?;
        self.vector_store
            .publish_resident_index()
            .map_err(|error| CorpusKitError::StoreUnavailable(format!("{error:?}")))?;
        // LAST durable write: a crash before this point retries from
        // per-provider coverage; a matching open avoids an O(corpus) scan.
        self.provider_configuration_store
            .mark_current(&self.provider_generation_token(), now_millis)?;
        Ok(())
    }
}
