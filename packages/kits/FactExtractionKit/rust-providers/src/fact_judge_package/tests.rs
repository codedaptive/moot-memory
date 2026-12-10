use super::model_files::load_failure_is_invalid;
use super::support::invalid;
use super::verified_before_load::verified_before_load;
use fact_extraction_kit::FactExtractionError;

#[test]
fn the_files_are_verified_again_before_the_model_loads() {
    let order = std::cell::RefCell::new(Vec::new());
    let loaded = verified_before_load(|| { order.borrow_mut().push("verify"); Ok(()) },
                                      || { order.borrow_mut().push("load"); Ok(7) });
    assert_eq!(loaded.unwrap(), 7);
    assert_eq!(*order.borrow(), ["verify", "load"]);
    let changed = verified_before_load::<i32>(|| Err(invalid("judge package file hash differs")),
                                              || panic!("a changed package never loads"));
    assert!(matches!(changed, Err(FactExtractionError::InvalidRequest(r)) if r == "judge package files changed before the model loaded"));
    let unloaded = verified_before_load::<i32>(|| Ok(()), || Err(invalid("bonsai judge: x")));
    assert!(matches!(unloaded, Err(FactExtractionError::InvalidRequest(r)) if r == "bonsai judge: x"));
}

#[test]
fn a_model_load_failure_is_an_invalid_package() {
    let mapped = load_failure_is_invalid(FactExtractionError::InferenceFailed("bonsai judge: x".into()));
    assert!(matches!(mapped, FactExtractionError::InvalidRequest(r) if r == "bonsai judge: x"));
    let kept = load_failure_is_invalid(FactExtractionError::InvalidRequest("y".into()));
    assert!(matches!(kept, FactExtractionError::InvalidRequest(r) if r == "y"));
}
