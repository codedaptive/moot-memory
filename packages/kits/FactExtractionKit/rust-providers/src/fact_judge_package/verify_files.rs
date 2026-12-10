use super::support::{invalid, sha256_file};
use super::JUDGE_MANIFEST_NAME;
use fact_extraction_kit::FactExtractionError;
use std::collections::BTreeMap;
use std::path::Path;

/// The package's regular files other than the manifest (and the install record
/// `mootx01 models install` writes, `model_runtime_kit::INSTALLED_PACKAGE_FILE`)
/// must be exactly the keys of `expected`, each with a matching SHA-256.
pub(super) fn verify_files(directory: &Path, expected: &BTreeMap<String, String>) -> Result<(), FactExtractionError> {
    fn walk(root: &Path, relative: &str, found: &mut BTreeMap<String, String>) -> Result<(), FactExtractionError> {
        let entries = std::fs::read_dir(root.join(relative)).map_err(|_| invalid("judge package is unreadable"))?;
        for entry in entries {
            let entry = entry.map_err(|_| invalid("judge package is unreadable"))?;
            let name = entry.file_name().into_string().map_err(|_| invalid("judge package filename is not UTF-8"))?;
            let path = if relative.is_empty() { name } else { format!("{relative}/{name}") };
            // symlink_metadata does not follow links, so a link is refused
            // rather than hashed through, as Swift's attributesOfItem does.
            let kind = entry.path().symlink_metadata().map_err(|_| invalid("judge package is unreadable"))?.file_type();
            if kind.is_dir() {
                walk(root, &path, found)?;
            } else if kind.is_file() {
                if path == JUDGE_MANIFEST_NAME || path == model_runtime_kit::INSTALLED_PACKAGE_FILE {
                    continue;
                }
                found.insert(path.clone(), sha256_file(&root.join(&path))?);
            } else {
                return Err(invalid("judge package holds a non-regular entry"));
            }
        }
        Ok(())
    }
    let mut found = BTreeMap::new();
    walk(directory, "", &mut found)?;
    if !found.keys().eq(expected.keys()) {
        return Err(invalid("judge package file set differs"));
    }
    if &found != expected {
        return Err(invalid("judge package file hash differs"));
    }
    Ok(())
}
