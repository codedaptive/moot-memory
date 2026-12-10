use super::{BACKEND_ABI, INPUT_LIMIT};
use crate::fact_judge_package::{FactJudgePackage, JUDGE_MANIFEST_NAME};
use model_runtime_kit::export_receipt::{read_bytes, ModelPackageReceipt, FILE_NAME as RECEIPT_FILE_NAME};
use model_runtime_kit::{ModelAsset, ModelPackageDescriptor, RuntimeFailure};
use sha2::Digest as _;

/// The runtime descriptor for `package`. A listed file that is missing, or a
/// model package without a pinned receipt, is `AssetMismatch`; an invalid
/// receipt, or a peak below the package's installed bytes, `UnsupportedPackage`.
pub fn descriptor(package: &FactJudgePackage) -> Result<ModelPackageDescriptor, RuntimeFailure> {
    let asset = |relative: &str, sha256: &str| -> Result<ModelAsset, RuntimeFailure> {
        let path = package.directory.join(relative);
        let bytes = std::fs::metadata(&path).map_err(|_| RuntimeFailure::AssetMismatch)?.len();
        Ok(ModelAsset::new(&format!("judge/{relative}"), path.display().to_string(), sha256.to_string(),
            i64::try_from(bytes).map_err(|_| RuntimeFailure::UnsupportedPackage)?))
    };
    let mut assets = package.files_sha256.iter().map(|(path, sha)| asset(path, sha)).collect::<Result<Vec<_>, _>>()?;
    assets.push(asset(JUDGE_MANIFEST_NAME, &package.identity)?);
    assets.sort_by(|a, b| a.name.cmp(&b.name));
    let installed = assets.iter().try_fold(0i64, |n, a| n.checked_add(a.bytes)).ok_or(RuntimeFailure::UnsupportedPackage)?;
    let peak = if package.runtime.is_none() {
        installed.max(1)
    } else {
        let pin = package.files_sha256.get(RECEIPT_FILE_NAME).ok_or(RuntimeFailure::AssetMismatch)?;
        // One read: the bytes charged are the bytes checked against the pin.
        let bytes = read_bytes(&ModelPackageReceipt::path_in(&package.directory))
            .map_err(|_| RuntimeFailure::AssetMismatch)?;
        if format!("{:x}", sha2::Sha256::digest(&bytes)) != *pin { return Err(RuntimeFailure::AssetMismatch); }
        let receipt = ModelPackageReceipt::from_slice(&bytes).map_err(|_| RuntimeFailure::UnsupportedPackage)?;
        if receipt.measured_peak_bytes < installed { return Err(RuntimeFailure::UnsupportedPackage); }
        receipt.measured_peak_bytes
    };
    let mut descriptor = ModelPackageDescriptor {
        package_id: String::new(),
        checkpoint_revision: package.identity.clone(),
        // Empty: the manager's asset check requires the tokenizer hash to belong
        // to an asset named for a tokenizer, and the package's files are named by
        // their package paths; each is hashed as an asset.
        tokenizer_hash: String::new(),
        assets,
        architecture: package.architecture.clone(),
        precision: package.runtime.clone().unwrap_or_else(|| "none".into()),
        backend_abi: BACKEND_ABI.into(),
        adapter_version: package.prompt_format.clone(),
        supported_task_kinds: ["classification".into()].into(),
        languages: ["en".into()].into(),
        input_limit: INPUT_LIMIT,
        output_limit: 0,
        installed_bytes: installed,
        estimated_peak_bytes: peak,
    };
    descriptor.package_id = descriptor.derived_package_id()?;
    descriptor.validate_identity()?;
    Ok(descriptor)
}
