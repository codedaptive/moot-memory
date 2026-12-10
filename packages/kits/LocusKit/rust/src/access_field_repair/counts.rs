/// Rows written per table and accepted drawers and facts outside the trust floor
/// (S-41). Counts only: the repair reports no row content.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Counts {
    /// Drawers whose access the run wrote.
    pub drawers: usize,
    /// Facts whose access the run wrote.
    pub kg_facts: usize,
    /// Tunnels whose access the run wrote.
    pub tunnels: usize,
    /// Of the rows whose access the run wrote, those whose written bitmap fails
    /// a forbidden combination ([`check_forbidden_combinations`](substrate_lib::row_state::check_forbidden_combinations); LOCUSKIT_SPEC
    /// § FACT_SOURCE_REGRADE, Upgrade):
    /// an accepted row tightened above elevated (S-4), for instance. The count
    /// also includes rows whose state raw is undeclared ([`fileable`](super::fileable) is false
    /// for them). Every counted row is written anyway, since the repair only
    /// tightens and nothing leaks. A gated edit to a row that fails a forbidden
    /// combination is refused while its resulting bitmap still fails a check;
    /// an edit that clears the failing field (trust into 3-5, sensitivity down
    /// to elevated) or that moves the state is admitted.
    pub forbidden_combinations: usize,
    /// Declared accepted drawers whose post-repair trust raw (adjective bits
    /// 18-23) is outside 3..=5 (S-41), including unchanged rows on every run.
    /// An observation only: it adds no write and is excluded from [`Self::total`].
    pub accepted_outside_floor_drawers: usize,
    /// Declared accepted facts whose post-repair trust raw (adjective bits
    /// 18-23) is outside 3..=5 (S-41), including unchanged rows on every run.
    /// An observation only: it adds no write and is excluded from [`Self::total`].
    pub accepted_outside_floor_facts: usize,
}
