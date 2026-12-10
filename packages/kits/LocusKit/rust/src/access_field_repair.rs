//! The `mootx01 upgrade` repair that maps every undeclared access value an
//! estate holds to a declared one, and writes a drawer, fact or tunnel that is
//! secret and public together private, I-22 (LOCUSKIT_SPEC §
//! FACT_SOURCE_REGRADE, Upgrade). It also counts the rows it writes into a
//! forbidden combination, and every accepted drawer and fact whose post-repair
//! trust is outside 3..=5 (S-41), even when unchanged. The latter counts add no writes and no upgrade
//! step. A drawer it does not write keeps its stored fingerprint here;
//! [`crate::drawer_fingerprint_refresh`] rewrites every stale one after it.
//!
//! Why a repair: a row stored before the write gate's legal values existed can
//! hold a sensitivity field (adjective bits 6-11) between the four tiers or a
//! trust field (bits 18-23) above ambient (6). Every peer's inbound seam
//! refuses such a row ([`crate::fact_source_regrade::readable_adjective`]),
//! counts it as a conflict and never repairs it, so it would be refused on
//! every sync for good. The repair runs on SQLite estates only; PostgreSQL is
//! forward-only.

mod actor;
mod backfill;
mod counts;
mod counts_total;
mod declared;
mod fileable;
mod reason;
mod verb;
#[cfg(test)]
mod tests;

pub use self::actor::ACTOR;
pub use self::backfill::backfill;
pub use self::counts::Counts;
pub use self::declared::declared;
pub use self::fileable::fileable;
pub use self::reason::reason;
pub use self::verb::VERB;
