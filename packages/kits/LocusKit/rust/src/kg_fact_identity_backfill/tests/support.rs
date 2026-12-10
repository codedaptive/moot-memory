//! Fixtures shared by the identity backfill test suites.

use super::super::*;
pub(super) use std::sync::Arc;

pub(super) use persistence_kit::storage::{BackendConfiguration, EstateConfiguration};
pub(super) use persistence_kit::sqlite::SqliteStorage;

use crate::drawer::Drawer;
pub(super) use crate::drawer_store::DrawerStore;
pub(super) use crate::drawer_store_inmemory::InMemoryDrawerStore;
use crate::kg_fact::KGFact;
pub(super) use crate::test_scratch::ScratchDir;

pub(super) const NOW: i64 = 1_700_000_000_000;

/// The lineage the fake resolver mints for the one palace key the
/// tests use — the estate-side drawer carries it, so rule B resolves.
pub(super) fn palace_lineage() -> Uuid {
    Uuid::parse_str("AAAAAAAA-BBBB-CCCC-DDDD-EEEEEEEEEEEE").unwrap()
}

pub(super) fn palace_resolver(key: &str) -> Uuid {
    if key == "drawer_alpha_0001" {
        palace_lineage()
    } else {
        Uuid::nil()
    }
}

pub(super) fn null_resolver(_key: &str) -> Uuid {
    Uuid::nil()
}

pub(super) fn fact(id: &str, source: &str) -> KGFact {
    KGFact::new(
        id.to_string(),
        "s".to_string(),
        "p".to_string(),
        "o".to_string(),
        source.to_string(),
        NOW,
    )
}

pub(super) fn drawer(id_label: &str) -> Drawer {
    // Deterministic UUID-shaped id from the label (drawer row ids are
    // UUID strings; the v4 hex alphabet only needs stable digits).
    let mut hex = String::new();
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in id_label.bytes() {
        h ^= u64::from(b);
        h = h.wrapping_mul(0x1000_0000_01b3);
    }
    for i in 0..32 {
        hex.push(char::from_digit(((h >> (i % 16 * 4)) & 0xF) as u32, 16).unwrap());
    }
    let id = format!(
        "{}-{}-{}-{}-{}",
        &hex[0..8], &hex[8..12], &hex[12..16], &hex[16..20], &hex[20..32]
    );
    Drawer::new(&id, "content", "test-parent", "bilby", NOW, "test-v1")
}

/// Elevated sensitivity at bits 6–11 of the adjective bitmap
/// (scale-gapped raw 16) — a legal composition the write gate accepts.
pub(super) const ELEVATED_ADJECTIVE: i64 = 16 << 6;
