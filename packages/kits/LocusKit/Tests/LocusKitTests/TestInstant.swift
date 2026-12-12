import Foundation

/// The one fixed instant the LocusKitTests target passes as `now:` to
/// `DrawerStore(storage:...)`, `Estate.create`, `Estate.open`,
/// `KGFactIdentityBackfill.run`, `KGFactSearchProjectionBackfill.run`,
/// `Estate.expunge`, `BundleMaterializer.materializeRoom` and `rollUpWing`,
/// `Estate`'s `recall`, `withdraw`, `mutate`, `reanchor`, `captureDatasetHandle`,
/// `insertRecallTraces`, `setSSCFacts`, `setSpanIndexed` and `setFactsExtracted`,
/// `DrawerStore`'s `addDrawer`, `mutateState`, `mutateAdjective`, `mutateOperational`,
/// `mutateProvenance`, `setSpanIndexed`, `markFactExtractionRejected`,
/// `markFactExtractionSettled` and `insertRecallTraces`, and
/// `ContainerFingerprintStore`'s `rebuildRoom`,
/// `rollUpWing`, `rebuildAll`, `orIn` and `andInOperational` when a test has
/// no instant of its own.
/// 1_790_000_000 s is 2026-09-21T14:13:20Z: a fixed in-range date, so an
/// open's manifest stamps and clock seed do not depend on when the test runs.
enum TestInstant {
    static let now = Date(timeIntervalSince1970: 1_790_000_000)
}
