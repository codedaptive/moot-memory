import Foundation
import MootProductIdentity
import OSLog
import PersistenceKit
import SubstrateKernel
import SubstrateLib
import SubstrateTypes

extension AccessFieldRepair {
    /// Rows written per table and accepted drawers and facts outside the trust
    /// floor (S-41). Counts only: the repair reports no row content.
    public struct Counts: Sendable, Equatable {
        /// Drawers whose access the run wrote.
        public var drawers = 0
        /// Facts whose access the run wrote.
        public var kgFacts = 0
        /// Tunnels whose access the run wrote.
        public var tunnels = 0
        /// Of the rows whose access the run wrote, those whose written bitmap
        /// fails a forbidden combination (`ForbiddenCombinations.check`;
        /// LOCUSKIT_SPEC § FACT_SOURCE_REGRADE, Upgrade): an accepted row tightened above elevated (S-4), for
        /// instance. The count also includes rows whose state raw is undeclared
        /// (`fileable` is false for them). Every counted row is written anyway,
        /// since the repair only tightens and nothing leaks. A gated edit to a
        /// row that fails a forbidden combination is refused while its resulting
        /// bitmap still fails a check; an edit that clears the failing field
        /// (trust into 3-5, sensitivity down to elevated) or that moves the
        /// state is admitted.
        public var forbiddenCombinations = 0
        /// Declared accepted drawers whose post-repair trust raw (adjective bits
        /// 18-23) is outside 3...5 (S-41), including unchanged rows on every run.
        /// An observation only: it adds no write and is excluded from `total`.
        public var acceptedOutsideFloorDrawers = 0
        /// Declared accepted facts whose post-repair trust raw (adjective bits
        /// 18-23) is outside 3...5 (S-41), including unchanged rows on every run.
        /// An observation only: it adds no write and is excluded from `total`.
        public var acceptedOutsideFloorFacts = 0
        /// Creates write counts and the S-41 observation counts for one run.
        public init(drawers: Int = 0, kgFacts: Int = 0, tunnels: Int = 0, forbiddenCombinations: Int = 0,
                    acceptedOutsideFloorDrawers: Int = 0, acceptedOutsideFloorFacts: Int = 0) {
            self.drawers = drawers
            self.kgFacts = kgFacts
            self.tunnels = tunnels
            self.forbiddenCombinations = forbiddenCombinations
            self.acceptedOutsideFloorDrawers = acceptedOutsideFloorDrawers
            self.acceptedOutsideFloorFacts = acceptedOutsideFloorFacts
        }
        /// Rows whose access the run wrote, across the three tables. Excludes
        /// the S-41 observation counts, which do not cause writes.
        public var total: Int { drawers + kgFacts + tunnels }
    }
}
