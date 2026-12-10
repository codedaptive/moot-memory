use std::time::Duration;
use crate::onnx_call_bounds::OnnxCallBounds;

#[test]
fn deadline_contract_live_bounds() {
    let bounds = OnnxCallBounds::live();
    assert_eq!(bounds.load, Duration::from_secs(180));
    assert_eq!(bounds.lookup, Duration::from_secs(30));
    assert_eq!(bounds.run, Duration::from_secs(30));
}
