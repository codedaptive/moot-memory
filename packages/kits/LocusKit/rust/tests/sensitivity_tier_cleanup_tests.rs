//! Undeclared access values (LOCUSKIT_SPEC § FACT_SOURCE_REGRADE, Receiver,
//! addKGFact and Tunnels; Upgrade):
//! - the public `add_kg_fact` refuses a sensitivity raw between the four
//!   tiers, a trust raw above ambient (6) and secret with public, naming the
//!   field and never the value, and files every tier;
//! - the inbound seam refuses a tunnel whose sensitivity is between the tiers,
//!   whose trust is undeclared or that is secret and public together
//!   (LOCUSKIT_SPEC § FACT_SOURCE_REGRADE, Receiver, Tunnels), and a drawer or fact whose trust is undeclared, writing
//!   nothing.
//!
//! The ceiling's letter-case, type and undeclared-value refusals on all six
//! tables are pinned by the shared case list
//! (`sensitivity_ceiling_conformance.rs`); these tests drive the seam alone.
//!
//! The upgrade repair's count of accepted drawers and facts whose trust is
//! outside 3..=5 (ruling S-41) is pinned in `sensitivity_tier_cleanup_tests/accepted_floor.rs`
//! and `undeclared_state.rs`. The count adds no write: the repair writes only the
//! rows its existing mapping rewrites.
//!
//! The tests live under `sensitivity_tier_cleanup_tests/`; `support.rs` holds
//! the repair estate and row helpers the two repair files share.

mod support;
mod add_kg_fact_refusal;
mod inbound_seam_refusal;
mod accepted_floor;
mod undeclared_state;
