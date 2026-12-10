use std::time::Duration;
use crate::engine_reattempt_due::reattempt_due;

#[test]
fn deadline_contract_reattempt_due_conditions() {
    // Arguments: requested engine, currently on engine, attempts ended, elapsed.
    assert!(reattempt_due(true, false, false, None));
    assert!(reattempt_due(true, false, false, Some(Duration::from_secs(60))));
    assert!(reattempt_due(true, false, false, Some(Duration::from_secs(61))));
    assert!(!reattempt_due(true, false, true, None));
    assert!(!reattempt_due(true, true, false, None));
    assert!(!reattempt_due(false, false, false, None));
    assert!(!reattempt_due(true, false, false, Some(Duration::from_secs(59))));
}
