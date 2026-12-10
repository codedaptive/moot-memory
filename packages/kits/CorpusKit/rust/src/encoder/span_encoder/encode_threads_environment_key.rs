// encode_threads_environment_key.rs: `ENCODE_THREADS_ENVIRONMENT_KEY`, the encode-thread setting's environment key.

/// The environment key that sets how many seam calls `encode_spans` runs
/// at once: a positive integer. The candle runtime pays most of a BERT
/// forward on the calling thread (the activation, softmax and residual
/// adds are single-threaded elementwise passes; only the matmuls reach the
/// gemm pool), so one thread leaves the rest of the machine idle. Measured
/// on the membench aggregate (152k drawers of 32 spans each):
/// one thread used 1.4 of 18 cores and paid 64 drawers in 45 seconds.
///
/// The value is set, never implied: the harness and the service unit write
/// it out, and `configured_encode_threads` reports on stderr when it falls
/// back to the core count because the key is absent or malformed.
pub const ENCODE_THREADS_ENVIRONMENT_KEY: &str = "MOOTX01_ENCODE_THREADS";
