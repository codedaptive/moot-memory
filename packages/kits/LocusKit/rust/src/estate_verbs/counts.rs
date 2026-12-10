use crate::error::LocusKitError;
use crate::estate::Estate;

impl Estate {
    /// Count raw rows in the `drawers` table via `COUNT(*)`, bypassing all
    /// row-decode logic. Corrupt rows (e.g. a poison timestamp) are still
    /// counted. Used by the vault-export fail-loud path to distinguish
    /// "estate is genuinely empty" from "recall returned 0 because all rows
    /// are corrupt." Delegates to `DrawerStore::count_drawer_rows`.
    pub fn count_drawer_rows(&self) -> Result<usize, LocusKitError> {
        self.store.count_drawer_rows()
    }

    /// The drawer counts an estate status reports, by COUNT; no drawer row
    /// is read. Delegates to `DrawerStore::count_status_drawers`.
    pub fn count_status_drawers(&self) -> Result<crate::status_counts::DrawerStatusCounts, LocusKitError> {
        self.store.count_status_drawers()
    }

    /// The kg-fact counts an estate status reports. Delegates to
    /// `DrawerStore::count_status_kg_facts`.
    pub fn count_status_kg_facts(&self) -> Result<crate::status_counts::KGFactStatusCounts, LocusKitError> {
        self.store.count_status_kg_facts()
    }

    /// Count all rows in the `tunnels` table, tombstoned ones included, with
    /// one `COUNT(*)`; no row is decoded. Delegates to `DrawerStore::count_tunnel_rows`.
    pub fn count_tunnel_rows(&self) -> Result<usize, LocusKitError> {
        self.store.count_tunnel_rows()
    }

    /// Count all rows in the `kg_facts` table, retired ones included, with
    /// one `COUNT(*)`; no row is decoded. Delegates to `DrawerStore::count_kg_fact_rows`.
    pub fn count_kg_fact_rows(&self) -> Result<usize, LocusKitError> {
        self.store.count_kg_fact_rows()
    }
}
