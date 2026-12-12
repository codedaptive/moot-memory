//! Which runtime a model judge package must name in this port, checked before
//! its `prompt_format` (`fact_judge_package`). Swift twin: the runtime rule in
//! `FactJudgePackage.swift`, which runs `coreai`.
use crate::fact_judge_package::{
    CROSS_ENCODER_ARCHITECTURE, CROSS_ENCODER_V2_ARCHITECTURE, JUDGE_RUNTIME_CANDLE, JUDGE_RUNTIME_COREAI, JUDGE_RUNTIME_ONNX,
};
use fact_extraction_kit::FactExtractionError;

/// The runtime this port runs `architecture`'s model on: `onnx` for the
/// cross-encoder v1, `candle` for the Bonsai judges. `check_judge_runtime`
/// refuses the cross-encoder v2 before this runtime is compared.
fn runtime_run_here(architecture: &str) -> &'static str {
    match architecture {
        CROSS_ENCODER_ARCHITECTURE => JUDGE_RUNTIME_ONNX,
        _ => JUDGE_RUNTIME_CANDLE,
    }
}

/// `runtime` for a model judge of `architecture`: the runtime this port runs
/// it on, else `InvalidRequest`. A cross-encoder v2 package on a known runtime
/// is refused by architecture, since this port runs it on none ("judge package
/// is cross-encoder-judge-v2; this port does not run it (Swift on coreai
/// only)"); for the other judges a known runtime is refused by name ("judge
/// package is for the <runtime> runtime; this port runs <its runtime>"). For
/// every judge another runtime is "unsupported judge runtime", and none is
/// "judge package names no runtime".
pub(crate) fn check_judge_runtime(architecture: &str, runtime: Option<&str>) -> Result<(), FactExtractionError> {
    let here = runtime_run_here(architecture);
    let reason = match runtime {
        Some(JUDGE_RUNTIME_CANDLE | JUDGE_RUNTIME_COREAI | JUDGE_RUNTIME_ONNX)
            if architecture == CROSS_ENCODER_V2_ARCHITECTURE =>
        {
            "judge package is cross-encoder-judge-v2; this port does not run it (Swift on coreai only)".to_owned()
        }
        Some(runtime) if runtime == here => return Ok(()),
        Some(runtime @ (JUDGE_RUNTIME_CANDLE | JUDGE_RUNTIME_COREAI | JUDGE_RUNTIME_ONNX)) => {
            format!("judge package is for the {runtime} runtime; this port runs {here}")
        }
        Some(_) => "unsupported judge runtime".to_owned(),
        None => "judge package names no runtime".to_owned(),
    };
    Err(FactExtractionError::InvalidRequest(reason))
}

#[cfg(test)]
#[path = "judge_runtime_rule_tests.rs"]
mod tests;
