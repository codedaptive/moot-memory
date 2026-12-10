//! The template library a selector package's selector uses, as activation loads it.
use super::{selector_package_architecture, FINDERS_V1_ARCHITECTURE, FINDERS_V1_REFUSAL, GLICLASS_V1_ARCHITECTURE, GLICLASS_V1_REFUSAL, TEMPLATE_IDENTITY_FORMAT};
use crate::arctic_selector::{template_directory_digest, template_file_digests};
use crate::fact_finders::{FactFinderPackage, FACT_FINDERS_ARCHITECTURE};
use fact_extraction_kit::FactTemplateLibrary;
use std::{collections::BTreeMap, path::Path};

/// The template library the selector in the package at `directory` uses,
/// loaded the way the product activation loads it: a finder package through
/// `FactFinderPackage` (GLiClass members for `gliclass-candle`), an Arctic
/// package from `templates/` under its manifest's `template_sha256` once the
/// manifest passes the checks Swift's `ArcticSelectorManifest` applies; a v1
/// GLiClass package is refused with `GLICLASS_V1_REFUSAL`, a v1 finder package
/// with `FINDERS_V1_REFUSAL`. `mootx01 upgrade`
/// re-projects stored template facts against this library. Swift:
/// `SelectorTemplatePackage.installedLibrary(directory:)`.
pub fn installed_template_library(directory: &Path) -> Result<FactTemplateLibrary, String> {
    match selector_package_architecture(directory)?.as_str() {
        FACT_FINDERS_ARCHITECTURE => FactFinderPackage::load(directory, "gliclass-candle", None).map(|package| package.library),
        GLICLASS_V1_ARCHITECTURE => Err(GLICLASS_V1_REFUSAL.into()),
        FINDERS_V1_ARCHITECTURE => Err(FINDERS_V1_REFUSAL.into()),
        "arctic-cls-multihead-v1" => {
            // Every manifest and template check Swift's `ArcticSelectorManifest`
            // applies: diagnostic flag, schema version, head order and kinds,
            // non-empty duplicate-free labels, threshold and top_k ranges, the
            // verified template file set and identity, and category and variant
            // labels equal to the templates. Two checks are stricter than
            // Swift's: an empty-string label is refused, and top_k must be a
            // JSON integer. Rust serve (`CandleArcticSelector::load` and the
            // runtime) checks a different set: it skips head order and the
            // per-file set and identity format (it checks the template
            // directory digest against `template_sha256`), and adds checks this
            // does not make (every `variant__*` head multilabel, a non-zero
            // `head_hidden_size`, the weights, config and tokenizer).
            let manifest: serde_json::Value = serde_json::from_slice(
                &std::fs::read(directory.join("selector_manifest.json")).map_err(|e| e.to_string())?,
            )
            .map_err(|_| "selector manifest is not JSON".to_string())?;
            let heads = manifest.get("heads").and_then(|v| v.as_object());
            let head_order: Option<Vec<&str>> = manifest.get("head_order").and_then(|v| v.as_array())
                .and_then(|a| a.iter().map(|v| v.as_str()).collect());
            // A head's labels when they are non-empty strings without duplicates.
            let head_labels = |head: &serde_json::Value| -> Option<Vec<String>> {
                let labels: Vec<String> = head.get("labels")?.as_array()?.iter()
                    .map(|v| v.as_str().map(str::to_owned)).collect::<Option<_>>()?;
                let distinct: std::collections::BTreeSet<&String> = labels.iter().collect();
                (!labels.is_empty() && distinct.len() == labels.len() && labels.iter().all(|l| !l.is_empty())).then_some(labels)
            };
            let heads_valid = match (heads, &head_order) {
                (Some(heads), Some(order)) => {
                    let named: std::collections::BTreeSet<&str> = order.iter().copied().collect();
                    named.len() == order.len() && named == heads.keys().map(String::as_str).collect()
                        && heads.get("categories").and_then(|h| h.get("kind")).and_then(|k| k.as_str()) == Some("multilabel")
                        && heads.values().all(|h| matches!(h.get("kind").and_then(|k| k.as_str()), Some("multilabel" | "categorical"))
                            && head_labels(h).is_some())
                }
                _ => false,
            };
            let threshold_valid = match manifest.get("threshold") {
                None | Some(serde_json::Value::Null) => true,
                Some(v) => v.as_f64().is_some_and(|t| t.is_finite() && t > 0.0 && t < 1.0),
            };
            let top_k_valid = match manifest.get("top_k") {
                None | Some(serde_json::Value::Null) => true,
                Some(v) => v.as_u64().is_some_and(|k| k >= 1),
            };
            if manifest.get("diagnostic_only").and_then(|v| v.as_bool()) == Some(true)
                || manifest.get("schema_version").and_then(|v| v.as_u64()) != Some(1)
                || !heads_valid || !threshold_valid || !top_k_valid
            {
                return Err("invalid selector package manifest".into());
            }
            let files: BTreeMap<String, String> = manifest.get("template_files_sha256").cloned()
                .and_then(|v| serde_json::from_value(v).ok()).unwrap_or_default();
            if manifest.get("template_identity_format").and_then(|v| v.as_str()) != Some(TEMPLATE_IDENTITY_FORMAT) || files.is_empty() {
                return Err("unsupported selector template identity".into());
            }
            let digest = manifest.get("template_sha256").and_then(|v| v.as_str())
                .ok_or_else(|| "selector manifest names no template_sha256".to_string())?;
            let templates = directory.join("templates");
            if template_file_digests(&templates)? != files {
                return Err("selector template files differ".into());
            }
            if template_directory_digest(&templates)? != digest {
                return Err("selector template identity differs".into());
            }
            let library = FactTemplateLibrary::load(&templates, digest.into())
                .map_err(|e| format!("invalid selector templates: {e}"))?;
            // The category head names exactly the templates, and a template
            // with variants has a multilabel `variant__<template>` head naming
            // exactly its variants.
            let labels = |head: &str| -> Option<std::collections::BTreeSet<String>> {
                let head = heads?.get(head)?;
                (head.get("kind")?.as_str()? == "multilabel").then_some(())?;
                Some(head_labels(head)?.into_iter().collect())
            };
            if labels("categories") != Some(library.templates.keys().cloned().collect()) {
                return Err("selector labels differ from templates".into());
            }
            for definition in library.templates.values().filter(|d| !d.variants.is_empty()) {
                if labels(&format!("variant__{}", definition.template)) != Some(definition.variants.keys().cloned().collect()) {
                    return Err("selector variant labels differ".into());
                }
            }
            Ok(library)
        }
        _ => Err("unsupported selector architecture".into()),
    }
}
