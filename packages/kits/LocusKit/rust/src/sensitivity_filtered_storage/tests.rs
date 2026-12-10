use super::*;

#[test]
fn read_error_kinds_never_include_error_payloads() {
    let marker = "private-stored-value-marker";
    for (error, kind) in [
        (StorageError::BackendUnavailable { reason: marker.into() }, "BackendUnavailable"),
        (StorageError::BackendError { underlying: marker.into() }, "BackendError"),
        (StorageError::CorruptStoredValue {
            table: marker.into(), column: marker.into(), stored_text: marker.into(),
        }, "CorruptStoredValue"),
        (StorageError::UndeclaredColumn { table: marker.into(), column: marker.into() }, "UndeclaredColumn"),
    ] {
        assert_eq!(read_error_kind(&error), kind);
        assert!(!read_error_kind(&error).contains(marker), "a diagnostic must not disclose stored data");
    }
}
