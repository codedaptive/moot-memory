use crate::drawer::Drawer;
use crate::error::LocusKitError;
use crate::estate::Estate;

impl Estate {
    /// Set bit 28 (`FACTS_EXTRACTED`) after one extraction attempt has
    /// completed successfully, including the valid zero-fact outcome.
    pub fn set_facts_extracted(&self, drawer_id: &str) -> Result<usize, LocusKitError> {
        self.store.set_facts_extracted(drawer_id)
    }

    pub fn set_facts_extracted_if_content_matches(
        &self, drawer_id: &str, expected_content: &str
    ) -> Result<usize, LocusKitError> {
        self.store.set_facts_extracted_if_content_matches(drawer_id, expected_content)
    }

    pub fn publish_extracted_facts(&self, source_id: &str, expected_content: &str,
        recipe_id: &str, facts: &[crate::kg_fact::KGFact], now: i64) -> Result<Option<usize>, LocusKitError> {
        self.store.publish_extracted_facts(source_id, expected_content, recipe_id, facts, now)
    }

    pub fn publish_extracted_facts_with_derivation(&self, source_id: &str, expected_content: &str,
        recipe_id: &str, facts: &[crate::kg_fact::KGFact], now: i64,
        context: &crate::fact_derivation_binding::FactDerivationPublicationContext,
        accept_derivation: &mut crate::fact_derivation_binding::FactDerivationAcceptanceWriter<'_>
    ) -> Result<Option<usize>, LocusKitError> {
        self.store.publish_extracted_facts_with_derivation(source_id, expected_content, recipe_id,
            facts, now, context, accept_derivation)
    }

    /// `DrawerStore::inherit_stored_fact_identities` for this estate's store.
    pub fn inherit_stored_fact_identities(&self, source_id: &str, work_key_digest: &str, facts: &[crate::kg_fact::KGFact])
        -> Result<Vec<crate::kg_fact::KGFact>, LocusKitError> {
        self.store.inherit_stored_fact_identities(source_id, work_key_digest, facts)
    }

    /// `DrawerStore::refresh_transferred_facts` for this estate's store.
    pub fn refresh_transferred_facts(&self, source_id: &str, facts: &[crate::kg_fact::KGFact], now: i64,
        context: &crate::fact_derivation_binding::FactDerivationPublicationContext,
        accept_derivation: &mut crate::fact_derivation_binding::FactDerivationAcceptanceWriter<'_>
    ) -> Result<Option<usize>, LocusKitError> {
        self.store.refresh_transferred_facts(source_id, facts, now, context, accept_derivation)
    }

    /// The distilled-fact duty's non-empty fact-extraction sources (live;
    /// active cluster or superseded), ordered by
    /// drawer id and paged by `after_drawer_id`.
    pub fn fact_extraction_debt_batch(
        &self,
        limit: usize,
        after_drawer_id: Option<&str>,
    ) -> Result<Vec<Drawer>, LocusKitError> {
        self.store.fact_extraction_debt_batch(limit, after_drawer_id)
    }

    /// Count of drawers whose current content has not completed fact
    /// extraction under the active recipe.
    pub fn count_fact_extraction_debt(&self) -> Result<usize, LocusKitError> {
        self.store.count_fact_extraction_debt()
    }

    /// Settle one source as rejected by the active recipe (bits 28 and 29).
    pub fn mark_fact_extraction_rejected(&self, source_id: &str, expected_content: &str,
        recipe_id: &str) -> Result<Option<usize>, LocusKitError> {
        self.store.mark_fact_extraction_rejected(source_id, expected_content, recipe_id)
    }

    /// Settle one source from a peer result this device accepted (bit 28
    /// alone, recipe-guarded).
    pub fn mark_fact_extraction_settled(&self, source_id: &str, expected_content: &str,
        recipe_id: &str) -> Result<Option<usize>, LocusKitError> {
        self.store.mark_fact_extraction_settled(source_id, expected_content, recipe_id)
    }

    /// Fact-extraction sources the active recipe rejected (bit 29 set).
    pub fn count_fact_extraction_rejected(&self) -> Result<usize, LocusKitError> {
        self.store.count_fact_extraction_rejected()
    }
}
