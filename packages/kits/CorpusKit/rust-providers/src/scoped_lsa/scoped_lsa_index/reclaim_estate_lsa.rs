//! `ScopedLsaIndex::reclaim_estate_lsa`.

use persistence_kit::{Column, StoragePredicate, TypedValue};

use super::super::{owned_building_generation, settle_owned_shadow};
use super::ScopedLsaIndex;

impl ScopedLsaIndex {
    /// Reclaims the legacy estate-wide `lsa-v1` model when it has a building
    /// shadow, a provider row, or vectors at its serving generation. An unfinished
    /// build is resumed and published at the same generation (CORPUSKIT_SPEC B-30).
    /// Guard reads share the settled path with resume, empty and publish, so a
    /// failure attempts to abandon the shadow and returns the original error. With no reclaim
    /// signal, this returns without beginning a shadow or writing anything.
    /// The registry row stays so a later begin allocates above every issued
    /// number (SYNAPSEKIT_SPEC B-16d, S-288). That row alone is not a reclaim
    /// signal: otherwise every GLK maintenance pass would issue a new number.
    pub fn reclaim_estate_lsa(&self) -> Result<(), String> {
        let legacy = "lsa-v1";
        // The Find step of CORPUSKIT_SPEC B-30: the first statement of the reclaim.
        let resumable = owned_building_generation(&self.vectors, legacy)?;
        let provider_tables = [
            "corpus_provider_basis",
            "corpus_provider_counts",
            "corpus_provider_count_references",
            "corpus_provider_vocab",
            "corpus_provider_coverage",
        ];
        // `true` when this call reclaimed `lsa-v1`; `false` when there was nothing to
        // reclaim and no shadow was begun.
        let outcome = (|| -> Result<bool, String> {
            let mut has_provider_rows = false;
            // Read basis first even with an owned shadow, so its failures settle
            // through the same abandon path as failures during the reclaim.
            for table in provider_tables {
                if !self.storage.row_store().query(
                    table,
                    Some(&StoragePredicate::Eq(
                        Column::new(table, "model_id"), TypedValue::Text(legacy.into()),
                    )),
                    &[], Some(1), None,
                ).map_err(|e| e.to_string())?.is_empty() {
                    has_provider_rows = true;
                    break;
                }
            }
            if resumable.is_none() && !has_provider_rows {
                // Superseded vector rows belong to SynapseKit's reclaim; only
                // rows at the serving generation count as estate LSA still in use.
                if self.storage.row_store().query(
                    "vectors",
                    Some(&StoragePredicate::And(vec![
                        StoragePredicate::Eq(
                            Column::new("vectors", "model_id"), TypedValue::Text(legacy.into()),
                        ),
                        StoragePredicate::Eq(
                            Column::new("vectors", "generation"),
                            TypedValue::Int(self.serving_generation(legacy)?),
                        ),
                    ])),
                    &[], Some(1), None,
                ).map_err(|e| e.to_string())?.is_empty() {
                    return Ok(false);
                }
            }
            // Resume an unfinished lsa-v1 shadow, or begin a new one.
            if resumable.is_none() {
                self.vectors.begin_shadow_generation(&[legacy]).map_err(|e| format!("{e:?}"))?;
            }
            self.vectors.replace_model_vectors(legacy, &[]).map_err(|e| format!("{e:?}"))?;
            self.vectors.publish_shadow_generation(&[legacy]).map_err(|e| format!("{e:?}"))?;
            Ok(true)
        })();
        // Both Ok values count as completed: a reclaim that published has nothing left
        // to abandon, and one with nothing to reclaim began no shadow.
        let reclaimed = settle_owned_shadow(&self.vectors, legacy, outcome, |_| true)?;
        if !reclaimed { return Ok(()); }
        for table in provider_tables {
            self.storage.row_store().delete(table, &StoragePredicate::Eq(Column::new(table, "model_id"), TypedValue::Text(legacy.into()))).map_err(|e| e.to_string())?;
        }
        Ok(())
    }
}
