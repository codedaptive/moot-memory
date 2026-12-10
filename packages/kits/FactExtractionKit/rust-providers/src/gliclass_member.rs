//! GLiClass finder member: a fine-tuned GLiClass over one finder's labels,
//! one subdirectory of a `kgf-finders-v2` package. The Swift twin is
//! `GliclassFinderMember.swift`; the shared vectors are
//! `Tests/Conformance/kgf_finders_v2.json` (package rules),
//! `gliclass_selector_v1.json` (rewrite, markers, scoring) and
//! `gliclass_prompt_ids_v1.json`.

mod gliclass_member_architecture;
mod gliclass_member_manifest;
mod member_manifest;
mod rewrite_source;

pub use gliclass_member_architecture::GLICLASS_MEMBER_ARCHITECTURE;
pub use gliclass_member_manifest::GliclassMemberManifest;
pub use member_manifest::MEMBER_MANIFEST;
pub use rewrite_source::rewrite_source;
