//! Concrete FactExtractionKit providers.
//!
//! This kit's models run in the process's `mootai` child, which
//! ModelRuntimeKit owns (its child, wire and worker loop): this crate supplies
//! the loader of its packages (`fact_extraction_host_registration`), the Tiny
//! extractor's operation (`tiny_extraction_operation`) and the Tiny's client
//! of the child (`tiny_extraction_client`). The candle engines require the
//! `candle` feature. The `mootai` binary is built by `apps/mootx01/rust`.
//! Model assets are local files supplied by the host.

pub mod nu_extract_architecture;
pub use nu_extract_architecture::NuExtractArchitecture;
/// The Tiny extractor's configuration, shared by every host of its engine.
pub mod nuextract_config;
/// The Tiny extractor's model name in the mootai child.
pub mod extractor_model;
pub use extractor_model::EXTRACTOR_MODEL;
/// The Tiny extractor's payloads on worker protocol 6.
pub mod tiny_payload;
/// The Tiny extractor's client of the process's mootai child.
pub mod tiny_extraction_client;
pub use tiny_extraction_client::{hosts, into_extraction_error, MootAINuExtractClient, HOSTED_ARCHITECTURES};
/// A judge package admitted in the mootai child from its own directory.
pub mod fact_judge_admission;

/// The compute ladder every candle fact-chain load walks (GPU, then CPU).
#[cfg(feature = "candle")]
pub mod candle_ladder;
/// The ModelRuntimeKit compute unit a fact-chain setting names.
pub mod model_compute_unit;
#[cfg(feature = "candle")]
pub mod candle_nuextract;
/// The Qwen2 forward the candle NuExtract engine runs: one shared f32 embedding
/// table for the embedding and the tied head.
#[cfg(feature = "candle")]
pub mod nuextract_qwen2;
#[cfg(feature = "candle")]
pub mod worker_command;
#[cfg(feature = "candle")]
mod tiny_engine;
/// The Tiny extractor's operation on the mootai wire.
#[cfg(feature = "candle")]
pub mod tiny_extraction_operation;
/// The Tiny extractor's bench workload for `mootai bench`.
#[cfg(feature = "candle")]
pub mod tiny_extraction_bench;
/// This kit's loader of its packages in the mootai child.
#[cfg(feature = "candle")]
pub mod fact_extraction_host_registration;
pub use nuextract_config::NuExtractWorkerConfig;

pub mod runtime_fact_extractor;
pub use runtime_fact_extractor::{RuntimeFactExtractor, NuExtractRuntimeBackendFactory};
pub mod tiny_fact_template_adapter;
pub use tiny_fact_template_adapter::{TinyFactTemplateAdapter, RuntimeTinyFactExtractor};
#[cfg(feature = "candle")]
pub mod gliclass_runtime;
#[cfg(feature = "candle")]
pub use gliclass_runtime::GliclassRuntimeBackendFactory;
#[cfg(feature = "candle")]
pub mod gliclass_member;
#[cfg(feature = "candle")]
pub use gliclass_member::GliclassMemberManifest;
/// The finder loop's parameters and pure steps (the product does not call them).
pub mod fact_finder_loop;
#[cfg(feature = "candle")]
pub mod fact_finders;
#[cfg(feature = "candle")]
pub use fact_finders::{FactFinder, FactFinderPackage, FactFinderSeed, FactFinderSelector, FactFinderVariant};
#[cfg(feature = "candle")]
pub mod selector_package;


pub mod native_fact_package;
pub mod nu_extract_export_receipt;
pub use nu_extract_export_receipt::NuExtractExportReceipt;

#[cfg(feature = "gguf-metadata")]
pub mod gguf_precision;


pub mod specialized_fact_templates;

pub mod focused_template_router;



#[cfg(feature = "candle")]
pub mod arctic_selector;
#[cfg(feature = "candle")]
pub use arctic_selector::{ArcticMemberManifest, CandleArcticSelector};
#[cfg(feature = "candle")]
mod check_source_window;
pub mod selected_tiny_fact_extractor;
pub use selected_tiny_fact_extractor::SelectedTinyFactExtractor;
pub mod fact_judge_package;
pub mod fact_judge_runtime;
pub mod jev_fact_judge;
pub use jev_fact_judge::{jev_fixed_key, jev_wall_clock, JevClock, JevFactJudge, JevJudgeSetup, JevKey, JevKeySource, JevTransport, NativeTlsJevTransport};
pub use fact_judge_package::{
    FactJudgeLoader, FactJudgePackage, StubFactJudge, BONSAI_HEADS_ARCHITECTURE, BONSAI_LORA_ARCHITECTURE, JUDGE_MANIFEST_SCHEMA_VERSION,
    JUDGE_RUNTIME_CANDLE, JUDGE_RUNTIME_COREAI, JUDGE_RUNTIME_ONNX,
};
mod judge_runtime_rule;
mod judge_start_chip;
pub mod bonsai_judge_text;
#[cfg(feature = "candle")]
pub mod bonsai_judge;
pub mod cross_encoder_judge_text;
pub mod cross_encoder_prompt_format;
/// The cross-encoder judge on ONNX Runtime, in every build (no `candle`).
pub mod cross_encoder_judge;
pub mod cross_encoder_scorer;
pub mod cross_encoder_session_signature;
pub mod onnx_cross_encoder;
#[cfg(feature = "candle")]
pub use bonsai_judge::{CandleBonsaiHeadsJudge, CandleBonsaiLoRAJudge};
