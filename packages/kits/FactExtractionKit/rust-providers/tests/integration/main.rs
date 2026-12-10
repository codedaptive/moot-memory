//! The crate's integration group (rule 11, S-456): tests that write and load
//! real files, such as whole finder packages in a temporary directory. Run it
//! with `make zone-test-one DIR=packages/kits/FactExtractionKit/rust-providers
//! GROUP=integration`, and one file with `CARGO_TEST_ARGS="<module>::"`.
//! Each test file is a module, with its feature gate here; every new file must
//! be declared below (a file with a folder of the same name declares its own
//! pieces). The helpers come from `tests/support/`: `env_path`,
//! `judge_candidate` and `non_empty_path` are shared with the validation
//! program, and `standalone_selector` with the unit program (`tests/main.rs`).

#[cfg(feature = "candle")]
mod arctic_selector_window_integration;
mod cross_encoder_judge_integration;
mod cross_encoder_judge_rc;
#[path = "../support/env_path.rs"]
mod env_path;
#[cfg(feature = "candle")]
mod fact_extraction_host_registration;
#[cfg(feature = "candle")]
#[path = "../support/gliclass_host_fixture.rs"]
mod gliclass_host_fixture;
#[cfg(feature = "candle")]
mod fact_finder_package_integration;
#[cfg(feature = "candle")]
mod fact_finder_package_span_budget;
mod fact_judge_start_chip_integration;
mod finder_loop_replay;
mod finder_loop_vector_integration;
#[cfg(unix)]
mod tiny_extraction_client;
#[cfg(unix)]
#[path = "../support/tiny_child.rs"]
mod tiny_child;
#[path = "../support/judge_candidate.rs"]
mod judge_candidate;
#[path = "../support/non_empty_path.rs"]
mod non_empty_path;
#[cfg(feature = "candle")]
#[path = "../support/standalone_selector.rs"]
mod standalone_selector;
