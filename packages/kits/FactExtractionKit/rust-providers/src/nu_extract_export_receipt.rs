//! The export receipt a NuExtract package carries beside its engine file
//! (`export-receipt.json` beside candle's `model.gguf`, or beside the Core AI
//! `.aimodel` directory). The export writes it; the product reads it and never
//! substitutes a constant for it. It is read by ModelRuntimeKit's receipt rules
//! (`model_runtime_kit::export_receipt`: the size bound, no symlink, a repeated
//! key keeps its first value, integers are JSON integers).
//!
//! - `prefill_tokens`: the one prefill shape. Core AI keeps a compiled program
//!   per input shape, so its engine pads every prompt to this shape; candle has
//!   no per-shape compilation and runs each prompt at its own length. Both
//!   engines refuse a longer prompt with `NeedsSubdivision`.
//! - `measured_peak_bytes`: the process peak measured at export for this engine
//!   at that shape. It is the package's admission charge.
//! - `precision`: a Core AI asset's weight precision. Candle reads precision from
//!   the GGUF header and does not consume this field. The value is declared by
//!   the export and not verified against the asset's weights.
//! - `weights_id` (optional): the checkpoint the weights were exported from,
//!   `<name>@<sha256>` (`model_runtime_kit::is_valid_weights_id`). When present
//!   it is the package descriptor's `checkpoint_revision`; `mootx01 models
//!   install` requires it and requires it to equal the models manifest's. A
//!   malformed value is refused.
//!
//! The product reads the receipt once, when it builds the package descriptor
//! (the receipt's hash joins the package identity), and again at load, checked
//! against that hash; the engines are handed `prefill_tokens` and never read the
//! file themselves. Twin of Swift `NuExtractExportReceipt`.

use std::path::{Path, PathBuf};

use fact_extraction_kit::FactExtractionError;
use model_runtime_kit::export_receipt::{read_bytes, ModelPackageReceiptError, FILE_NAME, SCHEMA_VERSION};
use serde_json::Value;

/// A NuExtract engine's export receipt (see the module note).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NuExtractExportReceipt {
    pub precision: Option<String>,
    pub weights_id: Option<String>,
    pub prefill_tokens: usize,
    pub measured_peak_bytes: i64,
}

impl NuExtractExportReceipt {
    /// The receipt location for an engine file or directory: its sibling.
    pub fn path_beside(engine: &Path) -> PathBuf {
        engine.parent().unwrap_or_else(|| Path::new("")).join(FILE_NAME)
    }

    /// Read and validate the receipt beside `engine`. A missing receipt is
    /// `Unavailable`; a symlink, another file type or an oversized file is
    /// `InvalidRequest`, as is content `from_slice` refuses.
    pub fn beside(engine: &Path) -> Result<Self, FactExtractionError> {
        let bytes = read_bytes(&Self::path_beside(engine)).map_err(|error| match error {
            ModelPackageReceiptError::Unavailable(message) => FactExtractionError::Unavailable(message),
            ModelPackageReceiptError::Invalid(message) => FactExtractionError::InvalidRequest(message),
        })?;
        Self::from_slice(&bytes)
    }

    /// Parse and validate receipt bytes. Unknown keys are ignored; a repeated
    /// key keeps its first value. Integers must be JSON integers: a fraction,
    /// an exponent, a string, a boolean or a negative number is refused, the
    /// same rule as the Swift twin.
    pub fn from_slice(bytes: &[u8]) -> Result<Self, FactExtractionError> {
        let invalid = |reason: &str| FactExtractionError::InvalidRequest(format!("NuExtract export receipt {reason}"));
        let root = model_runtime_kit::parse_first_wins_json(bytes);
        let entries = root.as_ref().and_then(Value::as_object).ok_or_else(|| invalid("does not parse"))?;
        // `as_u64` is `None` for a float token (`1024.0`, `1e3`), a negative or a non-number.
        let integer = |name: &str| entries.get(name).and_then(Value::as_u64);
        if integer("schema_version") != Some(SCHEMA_VERSION) {
            return Err(invalid("schema is unsupported"));
        }
        let precision = match entries.get("precision") {
            None | Some(Value::Null) => None,
            Some(Value::String(text)) if !text.is_empty() => Some(text.clone()),
            Some(_) => return Err(invalid("holds an empty or nonpositive value")),
        };
        let weights_id = match entries.get("weights_id") {
            None | Some(Value::Null) => None,
            Some(Value::String(text)) if model_runtime_kit::is_valid_weights_id(text) => Some(text.clone()),
            Some(_) => return Err(invalid("holds an invalid weights_id")),
        };
        let prefill_tokens = integer("prefill_tokens").and_then(|v| usize::try_from(v).ok()).filter(|v| *v > 0);
        let measured_peak_bytes = integer("measured_peak_bytes").and_then(|v| i64::try_from(v).ok()).filter(|v| *v > 0);
        match (prefill_tokens, measured_peak_bytes) {
            (Some(prefill_tokens), Some(measured_peak_bytes)) =>
                Ok(Self { precision, weights_id, prefill_tokens, measured_peak_bytes }),
            _ => Err(invalid("holds an empty or nonpositive value")),
        }
    }
}

#[cfg(test)]
#[path = "nu_extract_export_receipt_tests.rs"]
mod tests;
