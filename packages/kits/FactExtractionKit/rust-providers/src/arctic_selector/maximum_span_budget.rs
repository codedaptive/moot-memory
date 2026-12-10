//! The span split's content-token ceiling.
/// The split's content-token ceiling, which bounds a finder package's `span_budget`; each span
/// still runs on the smallest member graph that fits (`graph_length`).
pub(crate) const MAXIMUM_SPAN_BUDGET: usize = 2046;
