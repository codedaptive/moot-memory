// index_query.rs: `InvertedIndexStore::top_k` and `top_k_within`, served from the cached index.

use std::collections::HashMap;
use std::sync::atomic::Ordering;

use persistence_kit::StorageResult;

use super::InvertedIndexStore;
use crate::engine::bm25_weighting::{BM25Parameters, BM25Weighting};
use crate::engine::inverted_index::{Algorithm, InvertedIndex};
use crate::engine::sparse_types::SparseHit;

impl InvertedIndexStore {
    // MARK: — Convenience top-k

    /// Top-k BM25 hits for tokenized query terms, served from the cached index
    /// (built on the first query and after any mutation). Load errors are returned.
    pub fn top_k(
        &self,
        query_terms: &[String],
        k: usize,
        parameters: BM25Parameters,
        algorithm: Algorithm,
    ) -> StorageResult<Vec<SparseHit>> {
        self.try_with_index(parameters, |index, mapping| {
            let query = BM25Weighting::query_pairs(query_terms, mapping);
            if query.is_empty() {
                return Vec::new();
            }
            index.top_k(&query, k, algorithm)
        })
    }

    /// Top-k BM25 over the items `is_allowed` admits (scope-first lexical
    /// read, `InvertedIndex::scoped_top_k`). Load errors are returned.
    pub fn top_k_within(
        &self,
        query_terms: &[String],
        k: usize,
        parameters: BM25Parameters,
        is_allowed: &dyn Fn(&str) -> bool,
    ) -> StorageResult<Vec<SparseHit>> {
        self.try_with_index(parameters, |index, mapping| {
            let query = BM25Weighting::query_pairs(query_terms, mapping);
            index.scoped_top_k(&query, k, is_allowed)
        })
    }

    /// Run `query` against the cached index, building it first when the cache
    /// is empty or was built for different `parameters`. The tables are loaded
    /// into transient maps, the index is built, and the maps are dropped; only
    /// the built index is cached, and only if no mutation landed during the
    /// load (see `generation`). A failed load is returned and caches nothing.
    fn try_with_index<R>(
        &self, parameters: BM25Parameters,
        query: impl FnOnce(&InvertedIndex, &HashMap<String, u32>) -> R,
    ) -> StorageResult<R> {
        let lock_error = |_| persistence_kit::StorageError::BackendError { underlying: "keyword index cache lock poisoned".into() };
        {
            let cached = self.cached.lock().map_err(lock_error)?;
            if let Some((cached_parameters, index, mapping)) = cached.as_ref() {
                if *cached_parameters == parameters { return Ok(query(index, mapping)); }
            }
        }
        let built_from = self.generation.load(Ordering::Acquire);
        let (term_freqs, doc_lengths) = self.load_state()?;
        let (index, mapping) = BM25Weighting::build(&term_freqs, &doc_lengths, parameters);
        drop((term_freqs, doc_lengths));
        let mut cached = self.cached.lock().map_err(lock_error)?;
        if self.generation.load(Ordering::Acquire) != built_from { return Ok(query(&index, &mapping)); }
        let (_, index, mapping) = cached.insert((parameters, index, mapping));
        Ok(query(index, mapping))
    }
}
