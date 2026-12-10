
/// reindex marker jobs to a single well-known stream. Dedupe is performed via
/// NOT prevent duplicate jobs because the queue backend deduplicates only by
/// job ID (primary key), not by stream.
pub const REINDEX_STREAM_ID: &str = "reindex";

/// The raw key written into the estate's `manifest` table when a reindex is
/// owed. Written via `storage.row_store()` (the same PersistenceKit surface
/// `DrawerStore::set_meta` uses internally). Cleared only when a successful
/// rebuild completes — not by this function.
pub const REINDEX_MANIFEST_KEY: &str = "corpus_reindex_required";
