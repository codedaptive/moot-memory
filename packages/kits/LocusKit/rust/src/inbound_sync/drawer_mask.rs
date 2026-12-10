use super::*;

/// Drawer bits 27, 28 and 29: the drawer bits this device recomputes on every
/// inbound row.
pub const DRAWER_MASK: i64 =
    DrawerFeatureFlags::SPAN_INDEXED | DrawerFeatureFlags::FACTS_EXTRACTED | DrawerFeatureFlags::FACTS_REJECTED;
