extension CorpusContentEngine {
    /// The test seam for the content drain's per-pass claim bound: a test binds
    /// a smaller positive job count for its own task tree with
    /// `$contentDrainClaimLimitForTests.withValue`; nil (production) means
    /// and parallel tests never see each other's value. Public because
    /// GeniusLocusKit's tests import CorpusKit without `@testable`.
    ///
    /// The drain worker is the `Task` that `mountIngestQueue` creates, which
    /// mount (an estate open) for it to govern the worker, or around a direct
    /// `drainContentQueueOnce()` for that pass.
    @TaskLocal public static var contentDrainClaimLimitForTests: Int? = nil

    /// The claim bound a drain pass uses in the current task.
    static var contentDrainClaimLimitInForce: Int {
        contentDrainClaimLimitForTests ?? contentDrainClaimLimit
    }
}
