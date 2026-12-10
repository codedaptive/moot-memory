use fact_extraction_kit_providers::fact_judge_runtime::descriptor;
use fact_extraction_kit_providers::FactJudgePackage;
use std::path::Path;

/// Checks the package's activation descriptor: it must build, its
/// `estimated_peak_bytes` must equal the `measured_peak_bytes` of the
/// folder's `export-receipt.json`, and that peak must be at least its
/// `installed_bytes`. The receipt is read with a plain struct here, not the
/// kit's receipt type, so the expected peak does not come from the code under
/// test. Prints the three numbers.
pub fn activation_check(package_name: &str, dir: &Path, package: &FactJudgePackage) {
    #[derive(serde::Deserialize)]
    struct Receipt { measured_peak_bytes: i64 }
    let descriptor = descriptor(package)
        .unwrap_or_else(|error| panic!("{package_name}: activation descriptor failed: RuntimeFailure::{error:?}"));
    let bytes = std::fs::read(dir.join("export-receipt.json")).expect("export-receipt.json is unreadable");
    let measured = serde_json::from_slice::<Receipt>(&bytes).expect("export-receipt.json is invalid").measured_peak_bytes;
    let (peak, installed) = (descriptor.estimated_peak_bytes, descriptor.installed_bytes);
    assert_eq!(peak, measured, "{package_name}: activation estimated_peak_bytes {peak} is not the receipt's measured_peak_bytes {measured}");
    assert!(peak >= installed, "{package_name}: activation estimated_peak_bytes {peak} is below installed_bytes {installed}");
    println!("{package_name}: activation estimated_peak_bytes {peak} receipt measured_peak_bytes {measured} installed_bytes {installed}");
}
