use super::errors::invalid;
use super::float_tensors::float_tensors;
use candle_core::Tensor;
use fact_extraction_kit::FactExtractionError;
use std::collections::BTreeMap;
use std::path::Path;

/// The adapter's pairs keyed `layers.<i>.<key>`: exactly an `.a` and a `.b`
/// for each key; any other tensor name refuses it. Shapes are checked against
/// the base when the base loads.
pub(super) fn adapter_pairs(path: &Path) -> Result<BTreeMap<String, (Tensor, Tensor)>, FactExtractionError> {
    let mut tensors = float_tensors(path, "adapter")?;
    let mut slots: Vec<String> = tensors.keys().filter_map(|k| k.strip_suffix(".a").map(str::to_owned)).collect();
    slots.sort();
    let mut pairs = BTreeMap::new();
    for slot in slots {
        let a = tensors.remove(&format!("{slot}.a")).expect("listed above");
        let b = tensors.remove(&format!("{slot}.b")).ok_or_else(|| invalid(format!("the adapter's {slot} has no .b")))?;
        pairs.insert(slot, (a, b));
    }
    if let Some(extra) = tensors.keys().next() {
        return Err(invalid(format!("the adapter holds {extra}, which is not an .a/.b pair")));
    }
    if pairs.is_empty() {
        return Err(invalid("the adapter holds no tensors"));
    }
    Ok(pairs)
}
