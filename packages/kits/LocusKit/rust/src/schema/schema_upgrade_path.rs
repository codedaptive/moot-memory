/// What `mootx01 upgrade` does with an estate whose LocusKit ledger row
/// carries a given stored version (`upgrade_path`).
/// Must stay identical to the other port's declaration.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SchemaUpgradePath {
    /// No ledger row (0): a fresh estate; opening creates the current layout.
    Fresh,
    /// A supported stored version (10, 19, 20, 21, 22, 23 or 24): opening applies the
    /// ladder hops above it up to the current version.
    Upgrade { from: i32 },
    /// Already at the current version: nothing to apply.
    Current,
    /// Any other version. Newer than this build, or a pre-release development
    /// version (11–18) that only the surgery script moves. Refuse before the
    /// schema is opened, naming the version found.
    Unsupported { found: i32 },
}
