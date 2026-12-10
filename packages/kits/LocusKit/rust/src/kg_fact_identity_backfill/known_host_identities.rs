/// Every host identity compiled into a production `serverIdentity`/`server_identity`.
/// CLOSED by code audit, never guessed by string shape:
///   - "mootx01"         — the identity every Rust entry point uses, and Swift `ServeCommand` stamps.
///   - "aria-mcp-server" — the standalone server and the `ToolDispatcher` default parameter.
///   - "aria-mcp"        — the identity an earlier Rust standalone-server build wrote;
///                         estates written by that build still carry it.
///   - "Gateway"         — the App's `MootBridge` default `serverName`
///                         (`attachInMemory(serverName:)` and the
///                         catalog-record attach pass the same value),
///                         forwarded verbatim as the host identity for
///                         estates served through the App gateway.
pub const KNOWN_HOST_IDENTITIES: [&str; 4] =
    ["mootx01", "aria-mcp-server", "aria-mcp", "Gateway"];
