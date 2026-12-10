
use super::*;

/// `queue.sqlite` can host other streams (e.g. `"dreaming"`) concurrently;
/// this drainer claims only `"encode"` jobs via `drain_for_stream`.
pub(super) fn encode_stream_id() -> StreamId {
    StreamId("encode".to_string())
}
