// ---------------------------------------------------------------------------
// Tests
// The foreign-key resolver here is a test double keyed to fixed UUIDs —
// locus-kit must not depend on vault-kit. The REAL resolver
// (`DrawerMapping::lineage_id`) is injected by `mootx01 upgrade` and
// exercised end-to-end by vault-kit's re-import-after-backfill tests.
// ---------------------------------------------------------------------------

mod support;

mod classification;
mod schema_ladder;
