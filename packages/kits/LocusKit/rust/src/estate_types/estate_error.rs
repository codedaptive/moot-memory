use super::IdentityKeyUnavailableReason;

/// Errors thrown by `Estate` lifecycle and signing-identity methods.
///
/// Distinct from `LocusKitError` (substrate-layer SQLite and migration
/// faults), these cover manifest compatibility, owner credentials, and
/// identity key custody. Rust alone requires a host-supplied identity folder
/// for durable backends; Swift uses the Keychain.
#[derive(Debug, PartialEq, Eq)]
pub enum EstateError {
    /// A store operation failed — covers initialization, write, and
    /// query failures across all backends (SQLite, InMemory, Postgres).
    /// The associated message is the underlying diagnostic so callers
    /// can log it without re-wrapping `LocusKitError`.
    SubstrateUnavailable(String),

    /// A manifest key does not match the expected value. Per spec § 8.1:
    /// "ManifestMismatch — operation requires a manifest value not
    /// present (or incompatible)."
    ManifestMismatch {
        /// The manifest key that did not match (e.g. "bitmap_layout_version").
        key: String,
        /// The value found on disk.
        found: String,
        /// The value this build expects.
        expected: String,
    },

    /// `OwnerCredentials::owner_identifier` was empty. Raised before
    /// any database call is made so callers receive a structurally
    /// distinct error rather than a generic substrate failure.
    EmptyOwnerIdentifier,

    /// An identity store operation failed or refused an unsafe entry.
    /// The diagnostic names its path and cause, never private key bytes.
    IdentityKeyStore(String),

    /// A durable backend (or a store exposing no backend) needs an identity folder.
    IdentityFolderRequired,

    /// Exclusive storage refused an existing identity key for this estate.
    IdentityKeyExists {
        /// The estate whose key is already stored.
        estate_id: uuid::Uuid,
    },

    /// The cached identity cannot be used for signing.
    IdentityKeyUnavailable {
        /// The estate whose signing identity is unavailable.
        estate_id: uuid::Uuid,
        /// Non-federating posture, missing key, or a public-key mismatch.
        reason: IdentityKeyUnavailableReason,
    },
}
