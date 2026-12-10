//! `remove_cached_graph`: only the refused graph's own entry goes.

use super::*;

/// Only the entry naming exactly this graph goes; another graph's, a
/// link, and a name that is not digits stay.
#[cfg(unix)]
#[test]
fn only_the_graphs_own_entry_is_removed() {
    let dir = scratch("cache");
    let graph = dir.join("assets/Arctic-r1_l32.onnx");
    for (name, model) in [("111", graph.to_string_lossy().into_owned()), ("222", "/other/Arctic-r1_l64.onnx".into()),
                          ("abc", graph.to_string_lossy().into_owned())] {
        std::fs::create_dir_all(dir.join("cache").join(name)).unwrap();
        std::fs::write(dir.join("cache").join(name).join("model.txt"), model).unwrap();
    }
    std::fs::create_dir_all(dir.join("outside")).unwrap();
    std::fs::write(dir.join("outside/model.txt"), graph.to_string_lossy().as_bytes()).unwrap();
    std::os::unix::fs::symlink(dir.join("outside"), dir.join("cache/333")).unwrap();
    assert_eq!(remove_cached_graph(&dir.join("cache"), &graph).unwrap(), 1);
    assert!(!dir.join("cache/111").exists());
    assert!(dir.join("cache/222").exists() && dir.join("cache/abc").exists() && dir.join("outside/model.txt").exists());
    assert_eq!(remove_cached_graph(&dir.join("absent"), &graph).unwrap(), 0);
}

/// An entry that cannot be read (not UTF-8, mode 000)
/// beside the refused graph's is skipped; the refused one still goes.
#[cfg(unix)]
#[test]
fn an_unreadable_neighbour_does_not_keep_the_refused_entry() {
    use std::os::unix::fs::PermissionsExt;
    let dir = scratch("neighbour");
    let graph = dir.join("assets/Arctic-r1_l32.onnx");
    std::fs::create_dir_all(dir.join("cache/111")).unwrap();
    std::fs::write(dir.join("cache/111/model.txt"), graph_path_bytes(&graph).unwrap()).unwrap();
    std::fs::create_dir_all(dir.join("cache/100")).unwrap();
    std::fs::write(dir.join("cache/100/model.txt"), vec![0xff_u8; graph.as_os_str().len()]).unwrap();
    std::fs::create_dir_all(dir.join("cache/105")).unwrap();
    std::fs::write(dir.join("cache/105/model.txt"), graph_path_bytes(&graph).unwrap()).unwrap();
    std::fs::set_permissions(dir.join("cache/105/model.txt"), std::fs::Permissions::from_mode(0o000)).unwrap();
    let removed = remove_cached_graph(&dir.join("cache"), &graph).unwrap();
    // 105 is unreadable unless running as root; either way 111 goes and 100 stays.
    assert!(removed >= 1);
    assert!(!dir.join("cache/111").exists() && dir.join("cache/100").exists());
    let _ = std::fs::set_permissions(dir.join("cache/105/model.txt"), std::fs::Permissions::from_mode(0o644));
}

/// A UTF-8 graph path compares as its text on every platform, so an entry
/// holding that text is removed and one holding a longer path is not.
#[test]
fn a_utf8_graph_path_compares_as_its_text() {
    let dir = scratch("utf8");
    let graph = dir.join("assets").join("Arctic-r1_l32.onnx");
    let text = graph.to_str().unwrap();
    assert_eq!(graph_path_bytes(&graph), Some(text.as_bytes()));
    std::fs::create_dir_all(dir.join("cache").join("111")).unwrap();
    std::fs::write(dir.join("cache").join("111").join("model.txt"), text).unwrap();
    std::fs::create_dir_all(dir.join("cache").join("222")).unwrap();
    std::fs::write(dir.join("cache").join("222").join("model.txt"), format!("{text}x")).unwrap();
    assert_eq!(remove_cached_graph(&dir.join("cache"), &graph).unwrap(), 1);
    assert!(!dir.join("cache").join("111").exists() && dir.join("cache").join("222").exists());
}

/// On unix a graph path that is not UTF-8 matches the entry holding its
/// exact bytes, and not one holding the lossy text of those bytes.
#[cfg(unix)]
#[test]
fn a_non_utf8_graph_path_matches_its_exact_bytes() {
    use std::os::unix::ffi::OsStrExt;
    let dir = scratch("non-utf8");
    let graph = dir.join(std::ffi::OsStr::from_bytes(b"Arctic-\xff.onnx"));
    let exact = graph.as_os_str().as_bytes().to_vec();
    std::fs::create_dir_all(dir.join("cache/111")).unwrap();
    std::fs::write(dir.join("cache/111/model.txt"), &exact).unwrap();
    std::fs::create_dir_all(dir.join("cache/222")).unwrap();
    std::fs::write(dir.join("cache/222/model.txt"), graph.to_string_lossy().as_bytes()).unwrap();
    assert_eq!(remove_cached_graph(&dir.join("cache"), &graph).unwrap(), 1);
    assert!(!dir.join("cache/111").exists() && dir.join("cache/222").exists());
}
