// posting_cursor.rs: `PostingCursor`, the cursor over one posting list, and its navigation (`seek`, `advance`).

use super::item_ordinal::{ItemOrdinal, OrdinalPosting};
use super::BLOCK_SIZE;
#[cfg(test)]
use super::cursor_counters::CursorCounters;

// MARK: — Posting cursor (internal)

/// Cursor over one posting list for WAND and BMW iteration.
///
/// Every lookup is logarithmic: `seek` gallops forward from the current
/// position and binary-searches the bracket, and the block covering an item id
/// is found by `partition_point` over `block_last_ordinal`, starting at
/// `block_index`. Item ids within one list are distinct: the only builder,
/// `BM25Weighting::build`, takes a `TermFreqTable` whose per-term map is keyed
/// by item id, so each term holds one posting per item.
///
/// The cursor borrows the index's posting list and block arrays for the
/// duration of one query; nothing is copied per query.
#[derive(Debug, Clone)]
pub(super) struct PostingCursor<'a> {
    pub(super) term_id: u32,
    /// Global max_impact * query_weight (term upper bound for WAND).
    pub(super) term_ub: i32,
    pub(super) query_weight: i32,
    pub(super) postings: &'a [OrdinalPosting],
    /// Per-block max impacts.
    pub(super) block_max: &'a [i32],
    /// Per-block last item ordinal, ascending (for BMW skip).
    pub(super) block_last_ordinal: &'a [ItemOrdinal],
    /// Current index into postings. Only grows.
    pub(super) position: usize,
    /// Invariant: `block_index == position / BLOCK_SIZE`, the block holding the
    /// current posting. It only grows, like `position`. Every block before it
    /// ends at an item id below `current_ordinal`, so the block covering any item id
    /// `>= current_ordinal` is at `block_index` or later, and the block searches
    /// start there.
    pub(super) block_index: usize,
    /// Test-only work counters (`InvertedIndex::top_k_counting`); None on
    /// every query outside the crate's unit tests.
    #[cfg(test)]
    pub(super) counters: Option<std::rc::Rc<CursorCounters>>,
}

impl<'a> PostingCursor<'a> {
    /// Build a cursor at the head of `postings`.
    pub(super) fn new(
        term_id: u32,
        term_ub: i32,
        query_weight: i32,
        postings: &'a [OrdinalPosting],
        block_max: &'a [i32],
        block_last_ordinal: &'a [ItemOrdinal],
    ) -> Self {
        Self {
            term_id,
            term_ub,
            query_weight,
            postings,
            block_max,
            block_last_ordinal,
            position: 0,
            block_index: 0,
            #[cfg(test)]
            counters: None,
        }
    }

    /// Ordinal of the item at the cursor position; None if exhausted.
    pub(super) fn current_ordinal(&self) -> Option<ItemOrdinal> {
        self.postings.get(self.position).map(|p| p.ordinal)
    }

    pub(super) fn is_exhausted(&self) -> bool {
        self.position >= self.postings.len()
    }

    pub(super) fn current_impact(&self) -> i32 {
        self.postings[self.position].impact
    }

    pub(super) fn advance(&mut self) {
        self.move_to(self.position + 1);
    }

    /// Seek to the first posting with ordinal >= target; never moves backward.
    ///
    /// Gallops from `position` with steps 1, 2, 4, … until a posting at or past
    /// `target` (or the end) brackets the landing index, then binary-searches
    /// the bracket. Lands on the same index a linear scan would, in
    /// O(log distance) comparisons.
    pub(super) fn seek(&mut self, target: ItemOrdinal) {
        let count = self.postings.len();
        if self.position >= count || self.postings[self.position].ordinal >= target {
            return;
        }
        // postings[below] < target is known; `bound` is the first probe found
        // at or past target, or the end of the list.
        let mut below = self.position;
        let mut step = 1usize;
        let mut bound = count;
        while below + step < count {
            if self.postings[below + step].ordinal < target {
                below += step;
                step *= 2;
            } else {
                bound = below + step;
                break;
            }
        }
        let landing = below + 1
            + self.postings[below + 1..bound].partition_point(|p| p.ordinal < target);
        self.move_to(landing);
    }

    /// Set `position` and keep `block_index` equal to its block.
    fn move_to(&mut self, position: usize) {
        #[cfg(test)]
        if let Some(c) = &self.counters {
            c.posting_steps.set(c.posting_steps.get() + 1);
        }
        self.position = position;
        self.block_index = position / BLOCK_SIZE;
    }
}
