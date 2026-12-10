// SharedResidentRecoveryTests.swift
//
// Live recovery of a shared VectorStore handle (SPEC B-3a; R-313) and the
// commit-notification install boundary (S-280).
//
// A failed publication leaves the handle owed. The next publish rebuilds the
// serving resident state from the committed `vectors` rows, so it serves what
// is committed and nothing that was rolled back. Eight roots, each with a Rust
// twin of the same snake_case name (R-14 / R-260):
//   failedPublishRetryServesCommittedRows   failed publish, retry serves the committed rows
//   rolledBackStagingIsAbsentAfterPublish   rolled-back caller staging is never served
//   lateNotificationSurvivesRecoveryInstall a late foreign commit is applied after the snapshot install
//   callerStagingNonbinaryReplacementDoesNotPublish nonbinary caller staging over a pending binary position never publishes
//   notificationDuringDeleteInstallsWithoutAnotherPublish a notification queued while a delete holds the publication turn installs
//   shadowTransactionKeepsServingGraphResident    a committed shadow float batch leaves the serving graph resident (B-16a)
//   recoveryPreservesCumulativeShadowPeak         the shadow peak counts committed writes and survives recovery (B-16a)
//   retiredGenerationDeleteKeepsServingLanes      a retired-generation delete leaves the serving float lane and graph resident
// A ninth, racingWriteSurvivesRecovery (a committed write forces recovery to
// reread before installation), races a real writer task against recovery and is
// in the integration group:
// Tests/Integration/SynapseKitIntegrationTests/SharedResidentRecoveryIntegrationTests.swift.
//
// The failure is real: the sidecar directory is removed between the window's
// staging and its publish, so the window's sidecar write fails. A memory-only
// publish has no sidecar to fault, so failed-publication cases use a sidecar;
// memory-only late-delivery cases owe recovery through a real rollback.
// Sequencing uses a storage decorator with a one-shot hook that runs after a
// transaction commits, and an observer decorator over PersistenceKit's own change
// deliveries are awaited on that stream. The store applies notifications on its
// own task. The store's handling of a notification is observed through its next
// observes completion of its installs, so assertions need neither polling nor sleeps.
//
// This file declares the suite and its traits. Its cases live in extensions, one
// file per behaviour: +FailedPublish, +Notifications, +DeleteNotification,
// +ServingLanes and +RetiredGeneration. Its member alias is in +Fixtures. Shared
// fixtures: SynapseKitTestSupport+*.swift.

import Testing

@Suite("SharedResidentRecovery", .serialized, .scratchDirectory)
struct SharedResidentRecoveryTests {
}
