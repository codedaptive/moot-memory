//! `NuExtractExportReceipt`'s reading rules.

use super::*;
use model_runtime_kit::export_receipt::MAXIMUM_BYTES;

#[test]
fn a_complete_receipt_reads_its_shape_peak_and_precision() {
    let receipt = NuExtractExportReceipt::from_slice(
        br#"{"schema_version":1,"precision":"q4","prefill_tokens":1024,"measured_peak_bytes":1095761920,"bits":4}"#).unwrap();
    assert_eq!(receipt, NuExtractExportReceipt { precision: Some("q4".into()), weights_id: None, prefill_tokens: 1024,
        measured_peak_bytes: 1_095_761_920 });
    let candle = NuExtractExportReceipt::from_slice(
        br#"{"schema_version":1,"prefill_tokens":1024,"measured_peak_bytes":900000000}"#).unwrap();
    assert_eq!(candle.precision, None);
}

#[test]
fn a_receipt_missing_a_value_or_out_of_range_is_refused() {
    for bad in [
        &br#"{"schema_version":2,"prefill_tokens":1024,"measured_peak_bytes":1}"#[..],
        br#"{"schema_version":1,"measured_peak_bytes":1}"#,
        br#"{"schema_version":1,"prefill_tokens":1024}"#,
        br#"{"schema_version":1,"prefill_tokens":0,"measured_peak_bytes":1}"#,
        br#"{"schema_version":1,"prefill_tokens":1024,"measured_peak_bytes":0}"#,
        br#"{"schema_version":1,"prefill_tokens":-1,"measured_peak_bytes":1}"#,
        br#"{"schema_version":1,"prefill_tokens":1024.5,"measured_peak_bytes":1}"#,
        br#"{"schema_version":1,"prefill_tokens":"1024","measured_peak_bytes":1}"#,
        br#"{"schema_version":1,"prefill_tokens":1024,"measured_peak_bytes":9223372036854775808}"#,
        br#"{"schema_version":1,"precision":"","prefill_tokens":1024,"measured_peak_bytes":1}"#,
        br#"{"schema_version":1,"precision":4,"prefill_tokens":1024,"measured_peak_bytes":1}"#,
        br#"{"schema_version":1,"prefill_tokens":1024.0,"measured_peak_bytes":1}"#,
        br#"{"schema_version":1,"prefill_tokens":1e3,"measured_peak_bytes":1}"#,
        br#"{"schema_version":1.0,"prefill_tokens":1024,"measured_peak_bytes":1}"#,
        br#"{"schema_version":1,"prefill_tokens":1024,"measured_peak_bytes":1.0e9}"#,
        br#"{"schema_version":1,"prefill_tokens":true,"measured_peak_bytes":1}"#,
        br#"[1]"#,
        br#"{"schema_version":1,"prefill_tokens":1024,"measured_peak_bytes":1,}"#,
        b"\xEF\xBB\xBF{\"schema_version\":1,\"prefill_tokens\":1024,\"measured_peak_bytes\":1}",
        b"{\0\"\0s\0\"\0:\x001\0}\0",
        br#"not json"#,
    ] {
        assert!(matches!(NuExtractExportReceipt::from_slice(bad), Err(FactExtractionError::InvalidRequest(_))),
            "{}", String::from_utf8_lossy(bad));
    }
}

#[test]
fn a_weights_id_is_read_when_well_formed_and_refused_when_not() {
    let id = "tiny-entry/q4-s42/best@8bb38b85313bb46a1d96648fbb6dfcb109d0e96780d9bf4f2894fea10fab9aac";
    let receipt = NuExtractExportReceipt::from_slice(format!(
        r#"{{"schema_version":1,"weights_id":"{id}","prefill_tokens":1024,"measured_peak_bytes":7}}"#).as_bytes()).unwrap();
    assert_eq!(receipt.weights_id.as_deref(), Some(id));
    for bad in ["\"best\"", "\"best@abc\"", "7", "\"\""] {
        assert!(NuExtractExportReceipt::from_slice(format!(
            r#"{{"schema_version":1,"weights_id":{bad},"prefill_tokens":1024,"measured_peak_bytes":7}}"#).as_bytes()).is_err(), "{bad}");
    }
}

#[test]
fn a_repeated_key_keeps_its_first_value_as_in_swift() {
    let receipt = NuExtractExportReceipt::from_slice(
        br#"{"schema_version":1,"prefill_tokens":512,"prefill_tokens":1024,"measured_peak_bytes":7}"#).unwrap();
    assert_eq!(receipt.prefill_tokens, 512);
}

#[cfg(unix)]
#[test]
fn a_symlinked_or_oversized_receipt_is_refused_unread() {
    let dir = std::env::temp_dir().join(format!("export-receipt-bounds-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let target = dir.join("target.json");
    std::fs::write(&target, br#"{"schema_version":1,"prefill_tokens":512,"measured_peak_bytes":7}"#).unwrap();
    std::os::unix::fs::symlink(&target, dir.join(FILE_NAME)).unwrap();
    assert!(matches!(NuExtractExportReceipt::beside(&dir.join("model.gguf")), Err(FactExtractionError::InvalidRequest(_))));
    std::fs::remove_file(dir.join(FILE_NAME)).unwrap();
    std::fs::write(dir.join(FILE_NAME), vec![b' '; (MAXIMUM_BYTES + 1) as usize]).unwrap();
    assert!(matches!(NuExtractExportReceipt::beside(&dir.join("model.gguf")), Err(FactExtractionError::InvalidRequest(_))));
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn the_receipt_is_read_beside_the_engine_file_and_its_absence_is_unavailable() {
    let dir = std::env::temp_dir().join(format!("export-receipt-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let gguf = dir.join("model.gguf");
    assert_eq!(NuExtractExportReceipt::path_beside(&gguf), dir.join(FILE_NAME));
    assert!(matches!(NuExtractExportReceipt::beside(&gguf), Err(FactExtractionError::Unavailable(_))));
    std::fs::write(dir.join(FILE_NAME), br#"{"schema_version":1,"prefill_tokens":512,"measured_peak_bytes":7}"#).unwrap();
    assert_eq!(NuExtractExportReceipt::beside(&gguf).unwrap().prefill_tokens, 512);
    std::fs::remove_dir_all(&dir).unwrap();
}
