use std::sync::Arc;
use std::time::Instant;

use model_runtime_kit::model_bench::{self, AfterLoad, BenchPlan, ModelBenchReport};
use model_runtime_kit::mootai_wire::hosted;
use model_runtime_kit::{ModelHost, ModelHostError};

use crate::extractor_model::EXTRACTOR_MODEL;
use crate::tiny_engine::TinyEngine;

use super::BENCH_PROMPT_TOKENS;

/// `prompts` generated one per call through the candle engine the worker's
/// `arguments` name, held by the host. The first call loads the engine (an
/// engine that does not load is recorded by the host itself, `off`); the
/// placement its load recorded, or the failure of its first prompt on the
/// loaded engine, is recorded as the host's load state. Swift's bench records
/// a failed load once more itself, so it can carry an engine refusal; candle
/// has none.
pub fn bench_extraction(host: &ModelHost, arguments: &[String], prompts: &[String], plan: BenchPlan,
                        now: &dyn Fn() -> Instant, after_load: AfterLoad<'_>) -> ModelBenchReport {
    let engine = || -> Result<Arc<TinyEngine>, String> {
        host.hosted_model(EXTRACTOR_MODEL, || TinyEngine::load(arguments.iter().cloned()).map_err(ModelHostError::Failed))
            .map_err(|e| e.to_string())
    };
    let generate = |engine: &TinyEngine, index: usize| -> Result<(), String> {
        engine.lock().generate_raw(&prompts[index], BENCH_PROMPT_TOKENS, None).map(|_| ()).map_err(|e| e.to_string())
    };
    model_bench::run(EXTRACTOR_MODEL, "nuextract", prompts.len(), plan, host, now, after_load, &mut || {
        let loaded = engine()?;
        generate(&loaded, 0).inspect_err(|error| host.record_failure(EXTRACTOR_MODEL, &ModelHostError::Failed(error.clone())))?;
        host.record_placement(EXTRACTOR_MODEL, hosted(loaded.take_placement()));
        Ok(())
    }, &mut |index| generate(&*engine()?, index))
}
