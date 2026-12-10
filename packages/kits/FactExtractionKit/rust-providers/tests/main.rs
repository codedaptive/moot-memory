//! One integration-test executable for the crate. Each test file is a module,
//! with its feature gate here. Run one file with `CARGO_TEST_ARGS="<module>::"`.
//! Autotests is off, so every new test file must be declared below. A file
//! with a folder of the same name declares its own pieces.

#[cfg(feature = "candle")]
mod arctic_member_export_parity;
#[cfg(feature = "candle")]
mod arctic_member_sizes_conformance;
#[cfg(feature = "candle")]
mod arctic_member_load_contract;
mod selected_tiny_span_budget;
#[cfg(feature = "candle")]
mod arctic_selector_policy_conformance;
mod conversational_native_values_tests;
mod cross_encoder_judge_conformance;
mod cross_encoder_judge_rc;
mod finder_loop_conformance;
#[cfg(feature = "candle")]
mod fact_finder_package_conformance;
#[cfg(feature = "candle")]
mod fact_judge_models_conformance;
mod fact_judge_package_rules;
mod fact_judge_stage_conformance_tests;
mod fact_parser_v2_conformance;
mod focused_bank_semantic_contract_tests;
#[cfg(feature = "candle")]
mod gliclass_selector_conformance_tests;
#[cfg(feature = "candle")]
mod gliclass_selector_export_parity;
mod jev_fact_judge_tests;
mod native_fact_value_recipe_tests;
#[path = "support/non_empty_path.rs"]
mod non_empty_path;
#[cfg(feature = "candle")]
#[path = "support/standalone_selector.rs"]
mod standalone_selector;
mod non_empty_path_tests;
#[cfg(feature = "candle")]
mod nuextract_fixed_shape_live;
#[cfg(feature = "candle")]
mod nuextract_qwen2_parity;
mod p09_template_routing_tests;
mod tiny_prompt_v2_conformance;
