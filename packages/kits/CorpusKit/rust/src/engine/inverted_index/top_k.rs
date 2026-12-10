// top_k.rs: `InvertedIndex::top_k`, exact WAND / Block-Max WAND top-k over built cursors.

use super::posting_cursor::PostingCursor;
use super::{Algorithm, InvertedIndex, QUANT_SCALE};
use crate::engine::sparse_types::SparseHit;
#[cfg(test)]
use super::cursor_counters::{CursorCounters, QueryWork};

impl InvertedIndex {
    // MARK: — Public API

    /// Exact top-k retrieval, score descending, item_id ascending on ties.
    ///
    /// - `query`: (term_id, query_weight: i32) pairs, already quantized.
    /// - `k`: number of results.
    /// - `algorithm`: `Wand` or `BlockMaxWand`. Results are identical.
    pub fn top_k(&self, query: &[(u32, i32)], k: usize, algorithm: Algorithm) -> Vec<SparseHit> {
        if k == 0 || query.is_empty() {
            return Vec::new();
        }
        let mut cursors = self.build_cursors(query);
        if cursors.is_empty() {
            return Vec::new();
        }
        self.ranked_hits(&mut cursors, k, algorithm)
    }

    /// `top_k` with the cursors' work counted: the same hits, plus the block
    /// lookups, block boundary comparisons and cursor moves the query made.
    /// Test seam.
    #[cfg(test)]
    pub(super) fn top_k_counting(&self, query: &[(u32, i32)], k: usize, algorithm: Algorithm) -> (Vec<SparseHit>, QueryWork) {
        if k == 0 || query.is_empty() {
            return (Vec::new(), QueryWork::default());
        }
        let counters = std::rc::Rc::new(CursorCounters::default());
        let mut cursors = self.build_cursors(query);
        for cursor in &mut cursors {
            cursor.counters = Some(counters.clone());
        }
        let hits = if cursors.is_empty() { Vec::new() } else { self.ranked_hits(&mut cursors, k, algorithm) };
        let work = QueryWork {
            block_lookups: counters.block_lookups.get(),
            boundary_comparisons: counters.boundary_comparisons.get(),
            posting_steps: counters.posting_steps.get(),
        };
        (hits, work)
    }

    /// Run `algorithm` over built cursors and convert to the SparseHit surface.
    fn ranked_hits(&self, cursors: &mut Vec<PostingCursor<'_>>, k: usize, algorithm: Algorithm) -> Vec<SparseHit> {
        let raw = match algorithm {
            Algorithm::Wand => self.run_wand(cursors, k),
            Algorithm::BlockMaxWand => self.run_bmw(cursors, k),
        };

        // Convert integer scores to SparseHit float surface; ordinals map back
        // to item ids here, at the boundary.
        raw.into_iter()
            .map(|(ordinal, score)| SparseHit {
                item_id: self.item_ids[ordinal as usize].clone(),
                impact: score as f32 / QUANT_SCALE as f32,
            })
            .collect()
    }

    // MARK: — Build cursors

    fn build_cursors(&self, query: &[(u32, i32)]) -> Vec<PostingCursor<'_>> {
        let mut cursors = Vec::new();
        for (term_id, qw) in query {
            let Some(posts) = self.sorted_postings.get(term_id) else { continue };
            if posts.is_empty() { continue }
            let max_imp = self.global_max_impact.get(term_id).copied().unwrap_or(0);
            // Clamp to i32::MAX to prevent overflow.
            let ub = (i64::from(max_imp) * i64::from(*qw)).min(i64::from(i32::MAX)) as i32;
            let bm = self.block_max_impacts.get(term_id).map_or(&[][..], Vec::as_slice);
            let bl = self.block_last_ordinals.get(term_id).map_or(&[][..], Vec::as_slice);
            cursors.push(PostingCursor::new(*term_id, ub, *qw, posts, bm, bl));
        }
        cursors
    }
}
