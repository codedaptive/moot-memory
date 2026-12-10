#[cfg(not(feature = "candle"))]
use super::support::invalid;
use super::verified_before_load::verified_before_load;
use super::verify_files::verify_files;
#[cfg(feature = "candle")]
use super::BONSAI_HEADS_ARCHITECTURE;
use super::CROSS_ENCODER_ARCHITECTURE;
use fact_extraction_kit::{FactExtractionError, FactJudge};
use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Arc;

/// A model that cannot load makes the package invalid, as Swift's init throws
/// it: a load-time `InferenceFailed` (a tensor read) is reported as
/// `InvalidRequest`; every other error is kept.
pub(super) fn load_failure_is_invalid(error: FactExtractionError) -> FactExtractionError {
    match error {
        FactExtractionError::InferenceFailed(reason) => FactExtractionError::InvalidRequest(reason),
        other => other,
    }
}

/// The small files a package's read checks, before any model loads: the
/// cross-encoder's tokenizer (`CrossEncoderTokenizer::load`), in every build;
/// a Bonsai package's tokenizer (`bonsai_judge::check_tokenizer`), which needs
/// the `candle` runtime: without it a Bonsai package is refused here, after
/// its manifest and files validate.
pub(super) fn check_model_files(directory: &Path, architecture: &str, files: &BTreeMap<String, String>) -> Result<(), FactExtractionError> {
    let tokenizer = directory.join(&files["tokenizer"]);
    match architecture {
        CROSS_ENCODER_ARCHITECTURE => crate::cross_encoder_judge::CrossEncoderTokenizer::load(&tokenizer).map(|_| ()),
        #[cfg(feature = "candle")]
        _ => crate::bonsai_judge::check_tokenizer(&tokenizer),
        #[cfg(not(feature = "candle"))]
        _ => Err(invalid("this build has no candle runtime for a model judge")),
    }
    .map_err(load_failure_is_invalid)
}

/// Loads the model judge the package names, from its validated role paths.
/// The cross-encoder reads its tokenizer here and its ONNX model on the first
/// chunk it scores, so `files_sha256` is checked again just before that read
/// too (`verified_before_load`). Without the `candle` feature a Bonsai package
/// has no runtime and is refused.
pub(super) fn model_judge(
    directory: &Path,
    architecture: &str,
    files: &BTreeMap<String, String>,
    files_sha256: &BTreeMap<String, String>,
    max_tokens: usize,
) -> Result<Arc<dyn FactJudge>, FactExtractionError> {
    #[cfg(feature = "candle")]
    use crate::bonsai_judge::{CandleBonsaiHeadsJudge, CandleBonsaiLoRAJudge};
    use crate::cross_encoder_judge::CrossEncoderJudge;
    let path = |role: &str| directory.join(&files[role]);
    let (root, pins) = (directory.to_path_buf(), files_sha256.clone());
    let verify = move || verified_before_load(|| verify_files(&root, &pins), || Ok(()));
    let judge: Arc<dyn FactJudge> = match architecture {
        CROSS_ENCODER_ARCHITECTURE => Arc::new(CrossEncoderJudge::load(&path("model"), &path("tokenizer"), max_tokens, verify)
            .map_err(load_failure_is_invalid)?),
        #[cfg(feature = "candle")]
        BONSAI_HEADS_ARCHITECTURE => Arc::new(CandleBonsaiHeadsJudge::load(&path("base"), &path("tokenizer"), &path("heads"), max_tokens)
            .map_err(load_failure_is_invalid)?),
        #[cfg(feature = "candle")]
        _ => Arc::new(CandleBonsaiLoRAJudge::load(&path("base"), &path("tokenizer"), &path("adapter"), max_tokens)
            .map_err(load_failure_is_invalid)?),
        #[cfg(not(feature = "candle"))]
        _ => return Err(invalid("this build has no candle runtime for a model judge")),
    };
    Ok(judge)
}
