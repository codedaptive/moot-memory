//! Reanchor verb conformance suite (VERB-REA-01, I-19).
//!
//! Cases:
//!
//!   - DrawerStore::reanchor_gated room move
//!   - DrawerStore::reanchor_gated lattice move
//!   - DrawerStore::reanchor_gated audit event appended
//!   - DrawerStore::reanchor_gated absent row → DrawerNotFound
//!   - Estate::reanchor empty args → InvalidContent
//!   - Estate::reanchor non-existent rowID → DrawerNotFound
//!   - Estate::reanchor to new room
//!   - Estate::reanchor to new lattice
//!   - Estate::reanchor bitmaps unchanged
//!   - Estate::reanchor audit entry written
//!   - Estate::reanchor both room and lattice simultaneously
//!   - reanchor on a Pending, Contested or Accepted drawer: the gate admits
//!     Mutate as a self-loop there, bitmaps unchanged, one `mutate` audit row
//!   - reanchor on a Withdrawn drawer: the gate refuses Mutate, the refusal is
//!     `InvalidContent("reanchor rejected by gate: ...")`, nothing is written

#[cfg(test)]
mod tests;
