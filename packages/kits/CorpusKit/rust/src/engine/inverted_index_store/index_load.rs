// index_load.rs: `InvertedIndexStore` index building: the paged table load and `build_index`.

use std::collections::HashMap;

use persistence_kit::{Column, OrderClause, StoragePredicate, StorageResult, TypedValue};

use super::InvertedIndexStore;
use crate::engine::bm25_weighting::{BM25Parameters, BM25Weighting, TermFreqTable};
use crate::engine::inverted_index::InvertedIndex;

/// Rows per page when the term-frequency table is loaded to build the index.
/// The load walks the `(term, item_id)` primary key in pages so a large estate
/// never materialises the whole table as storage rows at once; each page is
/// folded into the term-frequency map and dropped before the next is read.
const LOAD_PAGE_ROWS: usize = 50_000;

impl InvertedIndexStore {
    // MARK: — Index building

    /// Read every row of `table` in `LOAD_PAGE_ROWS` pages in primary-key
    /// order (`key` = the primary-key columns, one or two), handing each row to
    /// `visit`. Each page resumes after the last key of the page before
    /// (keyset paging: every page is an index range scan, where an OFFSET would
    /// re-walk the skipped rows), so a large estate never materialises a whole
    /// table as storage rows, and the estate connection is held one page at a
    /// time. The cursor advances on every row read, so a row `visit` cannot use
    /// never stalls the walk.
    fn walk_pages(
        &self,
        table: &str,
        key: &[&str],
        columns: &[&str],
        mut visit: impl FnMut(&persistence_kit::StorageRow),
    ) -> StorageResult<()> {
        let rows = self.storage.row_store();
        let key_columns: Vec<Column> = key.iter().map(|k| Column::new(table, *k)).collect();
        let order: Vec<OrderClause> = key_columns.iter().cloned().map(OrderClause::ascending).collect();
        let mut after: Option<Vec<TypedValue>> = None;
        loop {
            // Tuple comparison (k1, k2) > (a1, a2) as k1 > a1 OR (k1 = a1 AND k2 > a2).
            let predicate = after.as_ref().map(|last| {
                let mut alternatives = Vec::with_capacity(key_columns.len());
                for (n, column) in key_columns.iter().enumerate() {
                    let mut all: Vec<StoragePredicate> = key_columns[..n]
                        .iter()
                        .zip(last)
                        .map(|(c, v)| StoragePredicate::Eq(c.clone(), v.clone()))
                        .collect();
                    all.push(StoragePredicate::Gt(column.clone(), last[n].clone()));
                    alternatives.push(StoragePredicate::And(all));
                }
                StoragePredicate::Or(alternatives)
            });
            let page = rows.query_projected(table, columns, predicate.as_ref(), &order, Some(LOAD_PAGE_ROWS), None)?;
            let full = page.len() == LOAD_PAGE_ROWS;
            for row in &page {
                let last: Option<Vec<TypedValue>> = key.iter().map(|k| row.get(k).cloned()).collect();
                if let Some(last) = last {
                    after = Some(last);
                }
                visit(row);
            }
            if !full {
                return Ok(());
            }
        }
    }

    /// Load the term frequencies and document lengths from the estate tables,
    /// page by page (`walk_pages`).
    pub(super) fn load_state(&self) -> StorageResult<(TermFreqTable, HashMap<String, usize>)> {
        let mut term_freqs = TermFreqTable::new();
        self.walk_pages("iix_termfreqs", &["term", "item_id"], &["term", "item_id", "freq"], |row| {
            if let (Some(TypedValue::Text(t)), Some(TypedValue::Text(i)), Some(TypedValue::Int(f))) =
                (row.get("term"), row.get("item_id"), row.get("freq"))
            {
                term_freqs.entry(t.clone()).or_default().insert(i.clone(), *f as usize);
            }
        })?;
        let mut doc_lengths = HashMap::new();
        self.walk_pages("iix_doclens", &["item_id"], &["item_id", "length"], |row| {
            if let (Some(TypedValue::Text(i)), Some(TypedValue::Int(l))) = (row.get("item_id"), row.get("length")) {
                doc_lengths.insert(i.clone(), *l as usize);
            }
        })?;
        Ok((term_freqs, doc_lengths))
    }

    /// Rebuild the `InvertedIndex` from the durable tables, returning any load error.
    ///
    /// `InvertedIndex` does not implement `Clone`, so this cannot hand out the
    /// cached copy by value: it always rebuilds. The hot query path is
    /// `top_k`, which reads the cache by reference under its lock.
    pub fn build_index(&self, parameters: BM25Parameters) -> StorageResult<(InvertedIndex, HashMap<String, u32>)> {
        let (term_freqs, doc_lengths) = self.load_state()?;
        Ok(BM25Weighting::build(&term_freqs, &doc_lengths, parameters))
    }
}
