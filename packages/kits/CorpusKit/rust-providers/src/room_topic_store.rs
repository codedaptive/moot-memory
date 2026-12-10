//! Independent room NMF basis and kind-3 chest vectors over the existing
//! generation registry. No per-drawer NMF family is created.
use corpus_kit::basis_store::BasisStore;
use persistence_kit::Storage;
use std::sync::Arc;
use synapsekit::VectorStore;

mod build;
mod currency;
mod query;
mod room_topic_build_options;
mod room_topic_build_report;
mod room_topic_chest;
mod room_topic_document;
mod room_topic_label;
mod room_topic_read;
mod store_core;
mod topic_basis;

pub use room_topic_build_options::RoomTopicBuildOptions;
pub use room_topic_build_report::RoomTopicBuildReport;
pub use room_topic_chest::RoomTopicChest;
pub use room_topic_document::RoomTopicDocument;
pub use room_topic_label::RoomTopicLabel;
pub use room_topic_read::RoomTopicRead;

pub struct RoomTopicStore { storage: Arc<dyn Storage>, vectors: Arc<VectorStore>, basis: BasisStore }
