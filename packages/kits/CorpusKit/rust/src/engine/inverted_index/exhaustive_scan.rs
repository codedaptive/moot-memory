// exhaustive_scan.rs: `InvertedIndex::exhaustive_scan` and `scoped_top_k`, the exact DAAT scans.

use std::collections::HashMap;

use super::item_ordinal::ItemOrdinal;
use super::{InvertedIndex, QUANT_SCALE};
use crate::engine::sparse_types::SparseHit;

impl InvertedIndex {
    /// Exhaustive DAAT full-scan for conformance gating.
    ///
    /// Scores every item in at least one query term's posting list.
    /// Used in tests to verify WAND/BMW correctness.
    pub fn exhaustive_scan(&self, query: &[(u32, i32)], k: usize) -> Vec<SparseHit> {
        if k == 0 || query.is_empty() {
            return Vec::new();
        }
        let mut scores: HashMap<ItemOrdinal, i64> = HashMap::new();
        for (term_id, qw) in query {
            let Some(posts) = self.sorted_postings.get(term_id) else { continue };
            for posting in posts {
                *scores.entry(posting.ordinal).or_insert(0) += i64::from(*qw) * i64::from(posting.impact);
            }
        }
        self.ranked_scores(scores, k)
    }

    /// Top-k over the items `is_allowed` admits, scored exactly (DAAT over
    /// the query terms' posting lists), item_id ascending on ties — the order
    /// `exhaustive_scan` produces, restricted by the predicate.
    ///
    /// The scope-first lexical read: a wing-scoped recall must rank the
    /// wing's own items, not filter the estate-wide top-k afterwards (a
    /// generic query's 1,000 best items across 20,000 tiny wings leave the
    /// wanted wing with nothing). WAND and BMW prune on estate-wide upper
    /// bounds and cannot honour a per-item admission, so the scoped read is
    /// the exact scan.
    pub fn scoped_top_k(
        &self,
        query: &[(u32, i32)],
        k: usize,
        is_allowed: &dyn Fn(&str) -> bool,
    ) -> Vec<SparseHit> {
        if k == 0 || query.is_empty() {
            return Vec::new();
        }
        let mut scores: HashMap<ItemOrdinal, i64> = HashMap::new();
        for (term_id, qw) in query {
            let Some(posts) = self.sorted_postings.get(term_id) else { continue };
            for posting in posts {
                // The admission predicate speaks item ids; map at the boundary.
                if !is_allowed(self.item_ids[posting.ordinal as usize].as_str()) { continue; }
                *scores.entry(posting.ordinal).or_insert(0) += i64::from(*qw) * i64::from(posting.impact);
            }
        }
        self.ranked_scores(scores, k)
    }

    /// Top-k of scored ordinals: score DESC, then ordinal ASC (= item_id ASC),
    /// mapped back to item ids.
    fn ranked_scores(&self, scores: HashMap<ItemOrdinal, i64>, k: usize) -> Vec<SparseHit> {
        let mut sorted: Vec<(ItemOrdinal, i64)> = scores.into_iter().collect();
        sorted.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
        sorted.truncate(k);
        sorted
            .into_iter()
            .map(|(ordinal, score)| SparseHit {
                item_id: self.item_ids[ordinal as usize].clone(),
                impact: score as f32 / QUANT_SCALE as f32,
            })
            .collect()
    }
}
