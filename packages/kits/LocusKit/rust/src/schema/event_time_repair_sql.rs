/// The v23 repair statement, identical on both backends: a NULL event time
/// becomes the row's creation time. Runs before the rebuild that makes the
/// column NOT NULL, so no populated estate can fail the hop.
/// Must stay identical to the other port's declaration.
pub const EVENT_TIME_REPAIR_SQL: &str =
    "UPDATE \"drawers\" SET \"eventTime\" = \"filedAt\" WHERE \"eventTime\" IS NULL";
