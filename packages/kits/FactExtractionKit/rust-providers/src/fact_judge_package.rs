//! A judge package: the directory `fact_extraction.judge_package` names.
//! `judge_manifest.json` states the judge and pins every other file, and the
//! package is valid only when every rule below holds; an invalid package
//! leaves fact extraction off, as an invalid selector package does.
//! Swift twin: `Sources/FactExtractionKitProviders/FactJudgePackage.swift`.
//!
//! Manifest rules:
//! - `schema_version` is 2 (contract 2.0.0 C17). A version 1 manifest is refused rather
//!   than read with its keep/discard `threshold` ignored: the judge only scores;
//! - `architecture` names a supported judge: `stub-judge-v1` (the test-only
//!   table judge), `bonsai-heads-v1` or `bonsai-lora-v1` (`bonsai_judge`),
//!   `cross-encoder-judge-v1` (`cross_encoder_judge`) or
//!   `cross-encoder-judge-v2` (Swift's Core AI judge, known here so a package
//!   for it on any known runtime is refused by architecture: this port does
//!   not run it);
//! - `runtime` names the runtime the package's model files are for: `coreai`
//!   (Swift), `candle` or `onnx`. This port runs the Bonsai judges on
//!   `candle` and the cross-encoder v1 on `onnx`; any other known runtime is
//!   refused by name, and the cross-encoder v2 on any known runtime by
//!   architecture (`judge_runtime_rule`), before the `prompt_format`. The
//!   stub has no model files, so its manifest carries no `runtime` (and no
//!   `files` or `max_tokens`);
//! - `prompt_format` is a non-empty format id; for a model judge it must be
//!   the architecture's own rendering on its runtime (`bonsai-heads-claim-v1`,
//!   `bonsai-lora-chat-v1`; `cross-encoder-nli-chunkmax-v2` for
//!   `cross-encoder-judge-v1` on `onnx`), the stub ignores it;
//! - `template_sha256` equals the selector package's library digest, so the
//!   judge and the selector agree on the templates;
//! - `files` maps each role the judge reads to a package-relative path, with
//!   exactly the judge's roles (candle `bonsai-heads-v1`: `base` GGUF,
//!   `heads` safetensors, `tokenizer`; `bonsai-lora-v1`: `base`, `adapter`
//!   safetensors, `tokenizer`; onnx `cross-encoder-judge-v1`: `model`
//!   (`model.onnx`), `tokenizer`). A path is `/`-separated with no
//!   empty, `.` or `..` component, and must be a file pinned in `files_sha256`;
//! - `max_tokens` (model judges only) is in 1..=2,047: for a Bonsai judge the
//!   longest judge text the package's base takes (the Core AI base's fixed
//!   input length, which the candle package states too, so both ports refuse
//!   the same texts: `bonsai_judge_text::length_refusal`); for the
//!   cross-encoder the pair length every chunk is cut and padded to
//!   (`cross_encoder_judge_text::length_refusal`);
//! - `start_chip` (model judges only, optional) is `gpu`, `neural_engine` or
//!   `cpu`; any other value is refused ("judge manifest start_chip must be
//!   gpu, neural_engine or cpu") after the roles and before the files are
//!   hashed (`judge_start_chip`). Swift's Core AI cross-encoder loads prefer
//!   that unit; this port's runtimes pick no unit from it. The stub does not
//!   read it;
//! - `files_sha256` names exactly the package's other regular files (paths
//!   relative to the package, `/`-separated; the manifest itself excluded)
//!   with each file's lowercase SHA-256. A symbolic link or any other
//!   non-regular entry refuses the package. Files are hashed as streams, so a
//!   model file is never read into memory whole;
//! - `default_switch` and `default_cut` are optional (`FactJudgeDefaults`):
//!   `on` or `off`, and a JSON number in 0..=1;
//! - the manifest is well formed for both ports' parsers
//!   (`json_is_well_formed`) and repeats no key (`json_has_duplicate_keys`),
//!   since it carries switch data both ports must read alike.
//!
//! Reading a package loads no model, but checks the model judge's small files
//! first: a Bonsai tokenizer; the cross-encoder's tokenizer shape. A model
//! judge's model loads on its first call (`LazyFactJudge`), as Swift compiles
//! its Core AI assets then, and the
//! product's judge loads, is charged and is unloaded through the runtime
//! manager (`fact_judge_runtime`).

mod bonsai_heads_architecture;
mod bonsai_lora_architecture;
mod cross_encoder_architecture;
mod cross_encoder_v2_architecture;
mod fact_judge_defaults;
mod fact_judge_loader;
mod fact_judge_package_impl;
mod judge_manifest_name;
mod judge_manifest_schema_version;
mod judge_runtime_candle;
mod judge_runtime_coreai;
mod judge_runtime_onnx;
mod lazy_fact_judge;
mod manifest;
mod manifest_checks;
mod model_files;
mod stub_fact_judge;
mod stub_judge_architecture;
mod stub_judge_table_name;
mod support;
mod verified_before_load;
mod verify_files;
#[cfg(test)]
mod tests;

pub use bonsai_heads_architecture::BONSAI_HEADS_ARCHITECTURE;
pub use bonsai_lora_architecture::BONSAI_LORA_ARCHITECTURE;
pub use cross_encoder_architecture::CROSS_ENCODER_ARCHITECTURE;
pub use cross_encoder_v2_architecture::CROSS_ENCODER_V2_ARCHITECTURE;
pub use fact_judge_defaults::FactJudgeDefaults;
pub use fact_judge_loader::FactJudgeLoader;
pub use fact_judge_package_impl::FactJudgePackage;
pub use judge_manifest_name::JUDGE_MANIFEST_NAME;
pub use judge_manifest_schema_version::JUDGE_MANIFEST_SCHEMA_VERSION;
pub use judge_runtime_candle::JUDGE_RUNTIME_CANDLE;
pub use judge_runtime_coreai::JUDGE_RUNTIME_COREAI;
pub use judge_runtime_onnx::JUDGE_RUNTIME_ONNX;
pub use stub_fact_judge::StubFactJudge;
pub use stub_judge_architecture::STUB_JUDGE_ARCHITECTURE;
pub use stub_judge_table_name::STUB_JUDGE_TABLE_NAME;
