//! The Tiny's candle engine as the mootai child hosts it, shared by its
//! operation (`tiny_extraction_operation`) and its bench
//! (`tiny_extraction_bench`), which load it under one model name.

use std::sync::{Mutex, MutexGuard};

use model_runtime_kit::{ModelPlacement, ModelPlacements};

use crate::candle_nuextract::CandleNuExtract;

/// The engine the worker's options name, and the placements its loads
/// recorded. The engine records into this record of its own, never into the
/// process's directly, so its own placement is read without comparing the
/// process's record before and after the load (another load may record
/// meanwhile).
pub(crate) struct TinyEngine {
    engine: Mutex<CandleNuExtract>,
    placements: ModelPlacements,
}

impl TinyEngine {
    /// The engine `arguments` name (`--gguf`, `--tokenizer`, ...), loaded on
    /// its ladder; `mootai` hosts the same engine from the options after its
    /// `--`. The options are read by `worker_command::parse_arguments`.
    pub(crate) fn load(arguments: impl Iterator<Item = String>) -> Result<Self, String> {
        let config = crate::worker_command::parse_arguments(arguments)?;
        let placements = ModelPlacements::default();
        let engine = CandleNuExtract::load(&config.gguf, &config.tokenizer, config.architecture,
            config.maximum_new_tokens, config.prefill_tokens, config.spec, config.preferred_unit, &placements)?;
        Ok(Self { engine: Mutex::new(engine), placements })
    }

    /// The engine, for one request at a time.
    pub(crate) fn lock(&self) -> MutexGuard<'_, CandleNuExtract> {
        self.engine.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    /// The placements the engine recorded since the last call, each recorded
    /// in the process's record (so the next answer carries it to the parent);
    /// the latest, when there is one.
    pub(crate) fn take_placement(&self) -> Option<ModelPlacement> {
        let unsent = self.placements.take_unsent();
        for placement in &unsent { ModelPlacements::shared().record(placement.clone()); }
        unsent.into_iter().last()
    }
}
