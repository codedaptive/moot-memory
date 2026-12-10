use model_runtime_kit::{ModelPackageDescriptor,ModelRuntimeBackend,RuntimeFailure};
use model_runtime_kit::mootai_child::MootAIChild;
use crate::NuExtractWorkerConfig;
use crate::tiny_extraction_client::MootAINuExtractClient;

use super::nu_extract_host::NuExtractHost;
use super::nu_extract_runtime_backend::NuExtractRuntimeBackend;

/// Supplies the Tiny extractor to the shared runtime in the process's mootai
/// child (`load_in`). No model or tokenizer is built at metadata-registration
/// time.
#[derive(Clone)]
pub struct NuExtractRuntimeBackendFactory { pub config:NuExtractWorkerConfig }
impl NuExtractRuntimeBackendFactory {
    /// The package serves structured generation, and the engine's files the
    /// configuration names are descriptor assets, so the manager's verification
    /// of the descriptor covers them. The child owns its executable separately.
    fn check(&self,descriptor:&ModelPackageDescriptor)->Result<(),RuntimeFailure> {
        if !descriptor.supported_task_kinds.contains("structured-generation") {
            return Err(RuntimeFailure::UnsupportedPackage);
        }
        for path in [&self.config.gguf_path,&self.config.tokenizer_path] {
            let text=path.to_str().ok_or(RuntimeFailure::UnsupportedPackage)?;
            if !descriptor.assets.iter().any(|asset|asset.path==text) {
                return Err(RuntimeFailure::AssetMismatch);
            }
        }
        Ok(())
    }

    /// The Tiny of this configuration hosted by `child` (its start options
    /// after `--`), which also hosts the process's other models. The child,
    /// not this configuration, names the executable, so the descriptor's
    /// engine files are checked and its executable is not.
    pub fn load_in(&self,child:&MootAIChild,descriptor:&ModelPackageDescriptor)
        ->Result<Box<dyn ModelRuntimeBackend>,RuntimeFailure> {
        self.check(descriptor)?;
        let client=MootAINuExtractClient::new(child.clone(),self.config.clone()).map_err(|_|RuntimeFailure::UnavailableBackend)?;
        Ok(Box::new(NuExtractRuntimeBackend {host:NuExtractHost::MootAI(client),descriptor:descriptor.clone(),
            verified_launches:0,assets_changed:false}))
    }
}
