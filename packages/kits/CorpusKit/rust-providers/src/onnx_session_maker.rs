//! What creating one shape's ONNX Runtime session needs, in a small
//! cloneable value, so the creation runs on a bounded call's helper thread
//! (`OnnxCallGate`) without the graph set.

use std::path::PathBuf;

use corpus_kit::encoder::EncoderError;
use ort::execution_providers::ExecutionProviderDispatch;
use ort::session::Session;

use crate::call_op::CallOp;
use crate::shape_ladder::InferenceShape;

/// The graph directory, the artifact and the intra-op thread count of every
/// session a graph set creates.
#[derive(Clone)]
pub(crate) struct OnnxSessionMaker {
    directory: PathBuf,
    artifact: String,
    intra_threads: usize,
}

impl OnnxSessionMaker {
    pub(crate) fn new(directory: PathBuf, artifact: String, intra_threads: usize) -> Self {
        Self { directory, artifact, intra_threads }
    }

    pub(crate) fn artifact(&self) -> &str {
        &self.artifact
    }

    /// `<directory>/<artifact>-<entrypoint>.onnx`.
    pub(crate) fn graph_path(&self, shape: InferenceShape) -> PathBuf {
        self.directory.join(format!("{}-{}.onnx", self.artifact, shape.entrypoint_name()))
    }

    /// A session for `shape` on `providers`; ONNX Runtime's error text when it
    /// cannot be created.
    pub(crate) fn create(&self, shape: InferenceShape, providers: &[ExecutionProviderDispatch]) -> Result<Session, String> {
        let path = self.graph_path(shape);
        Session::builder()
            .and_then(|builder| builder.with_execution_providers(providers))
            .and_then(|builder| builder.with_intra_threads(self.intra_threads))
            .and_then(|builder| builder.with_inter_threads(1))
            .and_then(|builder| builder.commit_from_file(&path))
            .map_err(|e| format!("{}: {e}", path.display()))
    }

    /// `create` as a bounded call's body: it owns copies of what it needs, and
    /// a creation error is `LoadFailed` with ONNX Runtime's text.
    pub(crate) fn creation(&self, shape: InferenceShape, providers: &[ExecutionProviderDispatch]) -> impl CallOp<Session> {
        let maker = self.clone();
        let providers = providers.to_vec();
        move || maker.create(shape, &providers).map_err(EncoderError::LoadFailed)
    }
}
