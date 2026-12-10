use model_runtime_kit::protocol::{MootAIPayload, WorkerRequest};
use model_runtime_kit::{ModelHost, ModelHostLoaders, ModelLoadState, ModelLoadStatus};

use super::tiny_extraction_operation;

#[test]
fn no_arguments_is_model_off() {
    let host = ModelHost::new(ModelHostLoaders::default());
    let op = tiny_extraction_operation(vec![]);
    let request = WorkerRequest {
        extraction: Some(MootAIPayload::encoding(&serde_json::json!({})).unwrap()),
        ..WorkerRequest::empty(1)
    };
    let response = (op.answer)(&request, &host);
    assert_eq!(response.error.as_deref(), Some("mootai hosts no NuExtract engine"));
    assert_eq!(response.error_code.as_deref(), Some("modelOff"));
    assert_eq!(host.load_states(), vec![ModelLoadStatus {
        model: "nuextract".into(),
        state: ModelLoadState::Off,
        unit: None,
        reason: Some("not hosted by this process".into()),
    }]);
}
