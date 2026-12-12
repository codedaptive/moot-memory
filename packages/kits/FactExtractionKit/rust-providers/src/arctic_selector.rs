//! Arctic CLS selector: a standalone selector package
//! (`arctic-cls-multihead-v1`) or a finder member (`arctic-finder-member-v1`).
//! Never substitutes retrieval weights. Tokenization is source preserving and
//! inference pads to the smallest listed size and rejects inputs above the largest.

mod arctic_findings;
mod arctic_head;
mod arctic_member_architecture;
mod arctic_member_manifest;
mod arctic_placement_request;
mod candle_arctic_selector;
mod candle_arctic_selector_config;
mod candle_arctic_selector_scoring;
mod candle_arctic_selector_weights;
mod fact_span_list_selector_for_candle_arctic_selector;
mod graph_length;
mod loaded;
mod manifest;
mod maximum_span_budget;
mod padded_inputs;
mod raw_arctic_member_manifest;
mod selector_tokenizer;
mod span_rule_version;
mod split_source;
mod template_directory_digest;
mod template_file_digests;
mod try_from_for_arctic_member_manifest;
mod validate_policy;
mod wordpiece_split_tokenizer;

pub use arctic_findings::arctic_findings;
pub use arctic_head::ArcticHead;
pub use arctic_member_architecture::ARCTIC_MEMBER_ARCHITECTURE;
pub use arctic_member_manifest::ArcticMemberManifest;
pub use candle_arctic_selector::CandleArcticSelector;
pub use graph_length::graph_length;
pub use padded_inputs::padded_inputs;
pub use span_rule_version::SPAN_RULE_VERSION;
pub use template_directory_digest::template_directory_digest;

pub(crate) use candle_arctic_selector_scoring::SOURCE_SPLIT_REQUIRED;
pub(crate) use maximum_span_budget::MAXIMUM_SPAN_BUDGET;
pub(crate) use split_source::split_source;
pub(crate) use template_file_digests::template_file_digests;
pub(crate) use wordpiece_split_tokenizer::wordpiece_split_tokenizer;

#[cfg(test)]
#[path = "arctic_span_budget_tests.rs"]
mod span_budget_tests;

#[cfg(test)]
mod tests;
