#if canImport(OSLog) && canImport(Darwin)
import Foundation
import MootProductIdentity
import OSLog

/// The guard on every Core AI engine rung. A compile that met a Neural Engine
/// refusal is never cached or used under the engine's label; the next unit
/// loads afresh.
///
/// When the engine has no resources (`Code=54 "no ANE resources (transient;
/// retry)"`), Core AI does not throw: MPSGraph logs the refusal and compiles
/// the whole graph for the GPU instead, and that GPU program is cached under
/// the asset's entry and reused by every later load. The SDK offers no query
/// of the unit a graph landed on, so the refusal is read where it is
/// recorded: this process's own unified log (`OSLogStore`, current process),
/// subsystem `com.apple.metalperformanceshadersgraph`, which carries
/// `ANE load failed!` and `Full compile with ANE as preferred device failed.
/// Falling back to full compile on GPU.` for exactly the refused compiles
/// (measured: 8 of 8 refused loads, none of 16 clean ones; the `Code=54` text
/// itself goes to stderr only).
///
/// `compile` runs a load (again after clearing the asset's entry when it
/// throws the purge signature), reads the log since the first attempt began,
/// and on a refusal removes the asset's compiled entry for this process (the
/// install's exact-path rule, `CoreAICompiledCache`) and throws
/// `CoreAIEngineRefusal`; the loaded value is dropped, never returned. Two
/// things are conservative by design: a refusal logged by another compile of
/// this process running at the same moment refuses this one too (more is
/// discarded, never less), and a log that cannot be read is a refusal. A log
/// that reads empty because logging is switched off (`OS_ACTIVITY_MODE=disable`)
/// is not taken as clean: `processLog` writes a canary with a fresh token under
/// the product's own subsystem and reads it back with the MPSGraph lines, and a
/// missing canary is an unreadable log, whatever switched logging off (the
/// variable's known values, `disable` and `off`, are refused at once first).
public enum CoreAIEngineGuard {
    /// The process's log messages of `subsystem` written at or after `since`.
    public typealias LogReader = @Sendable (_ since: Date) throws -> [String]

    /// The log subsystem that records a compile's engine refusal.
    public static let subsystem = "com.apple.metalperformanceshadersgraph"

    /// The texts that mark a refused compile (MPSGraph's own words).
    public static let refusalMarkers = ["ANE load failed!", "Full compile with ANE as preferred device failed"]

    /// Why the process log cannot be trusted as read.
    public struct LogUnavailable: Error, CustomStringConvertible {
        public let description: String
    }

    /// This process's unified log: the MPSGraph lines written since `since`,
    /// read only once a canary written just before the read is found in it
    /// (an empty read proves nothing unless logging was live).
    public static let processLog: LogReader = { since in
        if loggingSwitchedOff(ProcessInfo.processInfo.environment["OS_ACTIVITY_MODE"]) {
            throw LogUnavailable(description: "OS_ACTIVITY_MODE switches the process log off")
        }
        let canary = "core-ai-engine-guard canary " + UUID().uuidString
        Logger(subsystem: MootProductIdentity.Logging.subsystem, category: "CoreAIEngineGuard")
            .log("\(canary, privacy: .public)")
        let store = try OSLogStore(scope: .currentProcessIdentifier)
        var sawCanary = false
        let messages: [String] = try store.getEntries(at: store.position(date: since)).compactMap { entry in
            guard let log = entry as? OSLogEntryLog, log.date >= since else { return nil }
            if log.subsystem == MootProductIdentity.Logging.subsystem, log.composedMessage == canary { sawCanary = true }
            return log.subsystem == subsystem ? log.composedMessage : nil
        }
        guard sawCanary else { throw LogUnavailable(description: "the canary written to the process log did not read back") }
        return messages
    }

    /// Whether an `OS_ACTIVITY_MODE` value switches the process log off
    /// (`disable` or `off`, any case, as measured); a fast path, the canary decides.
    public static func loggingSwitchedOff(_ mode: String?) -> Bool {
        guard let mode = mode?.lowercased() else { return false }
        return mode == "disable" || mode == "off"
    }

    /// The log the guard reads: `processLog`, or a scripted log a test binds
    /// for its own task tree (`$logReader.withValue`).
    @TaskLocal public static var logReader: LogReader = processLog

    /// The first message of `messages` that marks a refused compile.
    public static func refusal(in messages: [String]) -> String? {
        messages.first { message in refusalMarkers.contains { message.contains($0) } }
    }

    /// Run `load`, the compile of `asset`; when it throws the purge signature
    /// (`isPurgedSpecialization`), clear the asset's entry and run `load` once
    /// more. Then read the log written since the first attempt started. A
    /// refusal there (or a log that cannot be read) removes the asset's
    /// compiled entry under `cacheRoot` for this process's name and throws
    /// `CoreAIEngineRefusal`, whether `load` returned or threw; with none, the
    /// last attempt's value or error is the result.
    public static func compile<T>(_ asset: URL, cacheRoot: URL = CoreAICompiledCache.defaultRoot,
                                  _ load: () async throws -> T) async throws -> T {
        // A small margin before the start, so a log entry stamped in the same
        // instant is never missed: the window can only grow, never shrink.
        let since = Date().addingTimeInterval(-0.05)
        let result: Result<T, any Error>
        do { result = .success(try await load()) }
        catch let error where isPurgedSpecialization(error) {
            // A clear that fails is logged as a fault and the retry goes ahead
            // anyway; if the purge persists, its error is the result.
            clearEntry(of: asset, cacheRoot: cacheRoot, subject: "the purged specialization")
            do { result = .success(try await load()) } catch { result = .failure(error) }
        } catch { result = .failure(error) }
        let evidence: String?
        do { evidence = refusal(in: try logReader(since)) }
        catch { evidence = "the process log could not be read: \(error)" }
        guard let evidence else { return try result.get() }
        // A clear that fails is logged and the refusal still stands, with 0 entries removed.
        let removed = clearEntry(of: asset, cacheRoot: cacheRoot, subject: "the refused compile")
        let refusal = CoreAIEngineRefusal(asset: asset.lastPathComponent, evidence: evidence, removedEntries: removed)
        Logger(subsystem: MootProductIdentity.Logging.subsystem, category: "CorpusKitProviders")
            .error("\(refusal.description, privacy: .public)")
        throw refusal
    }
}
#endif
