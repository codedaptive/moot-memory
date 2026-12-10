use super::*;

/// Even an error's free-text reason can carry stored data. Only the fixed
/// variant name is safe to include in an outbound read-failure diagnostic.
pub(super) fn read_error_kind(error: &StorageError) -> &'static str {
    match error {
        StorageError::BackendUnavailable { .. } => "BackendUnavailable",
        StorageError::SchemaMismatch { .. } => "SchemaMismatch",
        StorageError::MigrationFailed { .. } => "MigrationFailed",
        StorageError::ConstraintViolation { .. } => "ConstraintViolation",
        StorageError::PoolExhausted { .. } => "PoolExhausted",
        StorageError::TransactionConflict { .. } => "TransactionConflict",
        StorageError::TransactionEnded { .. } => "TransactionEnded",
        StorageError::TypeMismatch { .. } => "TypeMismatch",
        StorageError::RowNotFound { .. } => "RowNotFound",
        StorageError::DuplicateKey { .. } => "DuplicateKey",
        StorageError::InvalidQuery { .. } => "InvalidQuery",
        StorageError::AppendOnlyViolation { .. } => "AppendOnlyViolation",
        StorageError::BackendError { .. } => "BackendError",
        StorageError::CorruptStoredValue { .. } => "CorruptStoredValue",
        StorageError::InvalidConfiguration { .. } => "InvalidConfiguration",
        StorageError::FeatureGated { .. } => "FeatureGated",
        StorageError::InvalidIdentifier { .. } => "InvalidIdentifier",
        StorageError::UndeclaredColumn { .. } => "UndeclaredColumn",
        StorageError::SqliteInitializeFailed { .. } => "SqliteInitializeFailed",
    }
}
