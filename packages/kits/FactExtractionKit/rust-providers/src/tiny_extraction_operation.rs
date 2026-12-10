//! The Tiny extractor's operation on the mootai wire: its extraction and its
//! shaped prompt, answered by the candle engine the child hosts from its
//! worker options (FACTEXTRACTIONKIT_SPEC § Models in the mootai child).
//! Swift twin: `TinyExtractionOperation`.

use fact_extraction_kit::FactExtractionRequest;
use model_runtime_kit::mootai_wire::{failure, hosted};
use model_runtime_kit::protocol::{WorkerRequest, WorkerResponse};
use model_runtime_kit::{ModelComputeUnit, ModelHost, ModelHostError, ModelLoadState, MootAIOperation};

use crate::candle_nuextract::CandleNuExtract;
use crate::extractor_model::EXTRACTOR_MODEL;
use crate::tiny_engine::TinyEngine;
use crate::tiny_payload::{extraction_failure, extraction_success, tiny_refusal, ShapedPromptRequest};

#[cfg(test)]
mod tests;

/// The operation `extraction`: it serves the requests that select an
/// extraction or a shaped prompt, runs them on the chip the host gives the
/// Tiny (the GPU preferred: candle has no Neural Engine rung), and answers
/// them on the engine `arguments` name, loaded into the host on the first
/// request. Each answer records the placement the engine's load recorded
/// since the last one, as the host's load state of `EXTRACTOR_MODEL`. With no
/// `arguments` (no engine configured), every request it serves is refused
/// `modelOff` "mootai hosts no NuExtract engine" and `EXTRACTOR_MODEL` is
/// recorded not hosted, so off.
pub fn tiny_extraction_operation(arguments: Vec<String>) -> MootAIOperation {
    MootAIOperation {
        name: "extraction".into(),
        serves: Box::new(|request| request.extraction.is_some() || request.shaped_prompt.is_some()),
        unit: Box::new(|_, host| host.unit_for(EXTRACTOR_MODEL, ModelComputeUnit::Gpu)),
        answer: Box::new(move |request, host| answer(request, host, &arguments)),
    }
}

/// The answer over the host's engine: with no `arguments`, refused `modelOff`
/// and the Tiny recorded not hosted; waiting or off when the Tiny is; the
/// load's failure when the engine does not load; else the engine's answer.
fn answer(request: &WorkerRequest, host: &ModelHost, arguments: &[String]) -> WorkerResponse {
    if arguments.is_empty() {
        host.record_failure(EXTRACTOR_MODEL, &ModelHostError::NotHosted(EXTRACTOR_MODEL.into()));
        return WorkerResponse { error_code: Some("modelOff".into()),
            ..WorkerResponse::failure(request.request_id, "mootai hosts no NuExtract engine") };
    }
    if host.unit_for(EXTRACTOR_MODEL, ModelComputeUnit::Gpu).is_none() {
        let status = host.load_states().into_iter().find(|s| s.model == EXTRACTOR_MODEL);
        let error = ModelHostError::Unavailable { model: EXTRACTOR_MODEL.into(),
            state: status.as_ref().map_or(ModelLoadState::Off, |s| s.state), reason: status.and_then(|s| s.reason) };
        return failure(request.request_id, EXTRACTOR_MODEL, &error, host);
    }
    let engine = host.hosted_model(EXTRACTOR_MODEL, || {
        TinyEngine::load(arguments.iter().cloned()).map_err(ModelHostError::Failed)
    });
    let engine = match engine {
        Ok(engine) => engine,
        Err(error) => return failure(request.request_id, EXTRACTOR_MODEL, &error, host),
    };
    let response = tiny_answer(request, &mut engine.lock());
    if let Some(placement) = engine.take_placement() { host.record_placement(EXTRACTOR_MODEL, hosted(Some(placement))); }
    response
}

/// The Tiny's answer to one request: its refusals (`tiny_refusal`), then the
/// extraction or the shaped prompt.
fn tiny_answer(request: &WorkerRequest, extractor: &mut CandleNuExtract) -> WorkerResponse {
    let id = request.request_id;
    if let Some(refusal) = tiny_refusal(request) {
        return refusal;
    }
    let invalid = |error: String| WorkerResponse { error_code: Some("invalidRequest".into()),
        ..WorkerResponse::failure(id, error) };
    match (request.extraction.as_ref(), request.shaped_prompt.as_ref()) {
        (Some(extraction), None) => match extraction.decode::<FactExtractionRequest>() {
            Ok(extraction) => match extractor.extract(&extraction) {
                Ok(result) => extraction_success(id, &result),
                Err(error) => extraction_failure(id, error),
            },
            Err(error) => invalid(error),
        },
        (None, Some(shaped)) => match shaped.decode::<ShapedPromptRequest>() {
            Ok(shaped) => match extractor.generate_raw(&shaped.prompt, shaped.maximum_input_tokens,
                shaped.deadline_unix_milliseconds) {
                Ok(raw) => WorkerResponse::raw_success(id, raw),
                Err(error) => extraction_failure(id, error),
            },
            Err(error) => invalid(error),
        },
        // `tiny_refusal` has refused every other shape.
        _ => WorkerResponse::failure(id, "NuExtract worker request must select exactly one operation"),
    }
}
