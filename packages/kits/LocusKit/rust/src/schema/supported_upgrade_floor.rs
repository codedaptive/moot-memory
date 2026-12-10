/// The lowest stored schema version `mootx01 upgrade` brings to `SCHEMA_VERSION`
/// through v10 → v19 → v20 → v21 → v22 → v23 → v24. CE 1.0.35 and 1.0.37 shipped this
/// version. Must stay identical to the other port's declaration.
pub const SUPPORTED_UPGRADE_FLOOR: i32 = 10;
