use super::{
    FileSet, ARCTIC_ONNX_ARTIFACT, CANDLE_SET, CROSS_ENCODER_MODEL_ID,
    CROSS_ENCODER_ONNX_ARTIFACT,
};

/// The alternative complete file sets for each model ID: the candle set for
/// all three, and the ONNX Runtime set (`vocab.txt` plus the manifest's
/// `onnx_dir`, `<artifact>/`) for the two models with an ONNX export.
/// `minilm-l6-v2-w60` ships no ONNX export, so it has the candle set only.
pub(super) fn file_sets(model_id: &str) -> Option<&'static [FileSet]> {
    const CANDLE_ONLY: &[FileSet] = &[CANDLE_SET];
    const ARCTIC: &[FileSet] = &[
        CANDLE_SET,
        FileSet {
            files: &["vocab.txt"],
            graph_dir: Some(ARCTIC_ONNX_ARTIFACT),
        },
    ];
    const CROSS: &[FileSet] = &[
        CANDLE_SET,
        FileSet {
            files: &["vocab.txt"],
            graph_dir: Some(CROSS_ENCODER_ONNX_ARTIFACT),
        },
    ];
    match model_id {
        "minilm-l6-v2-w60" => Some(CANDLE_ONLY),
        "arctic-embed-s-w60" => Some(ARCTIC),
        CROSS_ENCODER_MODEL_ID => Some(CROSS),
        _ => None,
    }
}

#[cfg(test)]
#[path = "file_sets_tests.rs"]
mod tests;
