//! `remove_cached_graph`, and the path bytes a cache entry must hold.

use std::path::Path;

/// The bytes a cache entry's `model.txt` must hold to name `graph`. On unix
/// that is the path's own bytes, so a path that is not UTF-8 still matches
/// its entry exactly. Elsewhere it is the path's UTF-8 text, and a path that
/// is not valid UTF-8 has no bytes to compare (`None`) and names no entry:
/// a lossy conversion could make two different paths compare equal.
#[cfg(unix)]
pub(super) fn graph_path_bytes(graph: &Path) -> Option<&[u8]> {
    use std::os::unix::ffi::OsStrExt;
    Some(graph.as_os_str().as_bytes())
}

/// The bytes a cache entry's `model.txt` must hold to name `graph`: the
/// path's UTF-8 text, or `None` (no entry matches) when it is not UTF-8.
#[cfg(not(unix))]
pub(super) fn graph_path_bytes(graph: &Path) -> Option<&[u8]> {
    graph.to_str().map(str::as_bytes)
}

/// Remove the Core ML provider's compiled entry for `graph` under
/// `cache_dir`: each entry is `<cache_dir>/<digits>/` holding `model.txt`,
/// the graph's path. Only an entry that is a real directory, named by digits,
/// whose `model.txt` is a regular file holding exactly `graph`'s path bytes
/// (`graph_path_bytes`), is removed; no link is followed. A graph path with no
/// comparable bytes removes nothing. An entry that cannot be read is skipped,
/// never fatal: another tool's or a crashed write's entry must not keep the
/// refused one. Returns how many were removed.
pub fn remove_cached_graph(cache_dir: &Path, graph: &Path) -> Result<usize, String> {
    let entries = match std::fs::read_dir(cache_dir) {
        Ok(entries) => entries,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(0),
        Err(e) => return Err(format!("{}: {e}", cache_dir.display())),
    };
    let Some(want) = graph_path_bytes(graph) else { return Ok(0) };
    let mut removed = 0;
    for entry in entries {
        let Ok(entry) = entry else { continue };
        let name = entry.file_name().to_string_lossy().into_owned();
        let Ok(kind) = entry.file_type() else { continue };
        if !kind.is_dir() || name.is_empty() || !name.bytes().all(|b| b.is_ascii_digit()) { continue; }
        let named = entry.path().join("model.txt");
        let Ok(meta) = std::fs::symlink_metadata(&named) else { continue };
        // The length first, so a model.txt of any other size is never read.
        if !meta.file_type().is_file() || meta.len() != want.len() as u64 { continue; }
        let Ok(content) = std::fs::read(&named) else { continue };
        if content == want {
            std::fs::remove_dir_all(entry.path()).map_err(|e| format!("{}: {e}", entry.path().display()))?;
            removed += 1;
        }
    }
    Ok(removed)
}
