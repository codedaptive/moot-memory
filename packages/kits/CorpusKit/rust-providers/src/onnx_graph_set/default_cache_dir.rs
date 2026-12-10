//! `default_cache_dir`.

use std::path::PathBuf;

/// Where Core ML (and any other provider that compiles) keeps compiled
/// graphs for this process's user: `~/Library/Caches/mootx01/onnx-coreml` on
/// macOS, the temporary directory elsewhere. The spec's `<estate cache>` is
/// not known to the factories, which see a model directory only; one cache
/// per user serves every estate's copy of the same asset.
pub fn default_cache_dir() -> PathBuf {
    if cfg!(target_os = "macos") {
        if let Some(home) = std::env::var_os("HOME") {
            return PathBuf::from(home).join("Library/Caches/mootx01/onnx-coreml");
        }
    }
    std::env::temp_dir().join("mootx01-onnx-coreml")
}
