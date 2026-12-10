use fact_extraction_kit_providers::{
    fact_extraction_host_registration::fact_extraction_host_registration,
    tiny_extraction_operation::tiny_extraction_operation,
};
use model_runtime_kit::{ModelHost, ModelHostLoaders, ModelLoadState};
use model_runtime_kit::protocol::{HealthRequest, MootAIPayload, WorkerRequest};
use crate::env_path::env_path;
use crate::gliclass_host_fixture::{descriptor, empty_descriptor};

fn host() -> ModelHost {
    let mut loaders = ModelHostLoaders::default();
    loaders.register_backend(fact_extraction_host_registration(|_| None));
    loaders.register_operation(tiny_extraction_operation(vec![]));
    ModelHost::new(loaders)
}

#[test]
fn fact_extraction_host_registration_records_finder_placement() {
    // A real exported candle finder member; without one the test has nothing to load.
    let Some(directory) = env_path("MOOT_GLICLASS_FINDER_MEMBER") else { return };
    let descriptor = descriptor(&directory);
    let host = host();
    host.load_backend(&descriptor, None).expect("finder member loads");
    let states = host.load_states();
    let state = states.iter().find(|state| state.model == descriptor.package_id).expect("finder load state");
    assert!(matches!(state.state, ModelLoadState::Running | ModelLoadState::RunningLower));
    assert!(state.unit.is_some(), "finder load lost its placement: {state:?}");
}

#[test]
fn fact_extraction_host_registration_does_not_match_a_memberless_gliclass() {
    assert!(host().loaders().backend_loader_for(&empty_descriptor()).is_none());
}

macro_rules! operation_case {
    ($name:ident, $field:ident, $payload:expr, $expected:expr) => {
        #[test]
        fn $name() {
            let request = WorkerRequest { $field: Some($payload), ..WorkerRequest::empty(1) };
            let host = host();
            assert_eq!(host.loaders().operation_for(&request).map(|operation| operation.name.as_str()), $expected);
        }
    };
}
operation_case!(fact_extraction_host_registration_extraction, extraction,
    MootAIPayload::encoding(&serde_json::json!({})).unwrap(), Some("extraction"));
operation_case!(fact_extraction_host_registration_shaped_prompt, shaped_prompt,
    MootAIPayload::encoding(&serde_json::json!({})).unwrap(), Some("extraction"));
operation_case!(fact_extraction_host_registration_health, health, HealthRequest {}, None);
