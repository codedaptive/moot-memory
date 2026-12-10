// shared_store_open_error.rs: `shared_store_open_error`, a failed shared-store lookup as the open paths' error.

use super::CorpusKitError;

/// Maps a failed shared-store lookup (`VectorStore::shared_for`) to the error
/// the open paths return. A sidecar mismatch means the storage already has a
/// live store opened with a different sidecar, so this opener's configuration
/// cannot be honoured: it is `InvalidConfiguration`. Every other SynapseKit
/// failure stays a store failure, flattened to text as the rest of the open
/// path flattens store errors. The `Debug` form is used because
/// `SynapseKitError` has no `Display` implementation.
pub(crate) fn shared_store_open_error(error: synapsekit::SynapseKitError) -> CorpusKitError {
    match error {
        synapsekit::SynapseKitError::StoreConfigurationMismatch(message) => {
            CorpusKitError::InvalidConfiguration(message)
        }
        other => CorpusKitError::StoreUnavailable(format!("{other:?}")),
    }
}
