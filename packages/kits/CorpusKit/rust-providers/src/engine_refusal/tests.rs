//! The engine rule's unit tests, by the symbol they test; their shared imports
//! and the scratch-directory helper.

use std::time::Instant;

use super::*;
use super::process_log::*;
use super::remove_cached_graph::graph_path_bytes;
#[cfg(unix)]
use super::run_bounded::*;

/// A fresh scratch directory, removed when the returned guard drops.
fn scratch(tag: &str) -> crate::test_scratch::ScratchDir {
    crate::test_scratch::ScratchDir::new(&format!("engine-refusal-{tag}"))
}

mod refusal_since;
mod remove_cached_graph;
