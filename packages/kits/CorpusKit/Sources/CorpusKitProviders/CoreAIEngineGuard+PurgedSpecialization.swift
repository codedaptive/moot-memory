#if canImport(OSLog) && canImport(Darwin)
import Foundation
import MootProductIdentity
import OSLog

extension CoreAIEngineGuard {
    /// Whether `error` is the sign of a purged Neural Engine program: an
    /// `NSError` of domain `Foundation._GenericObjCError`, code 0. That is the
    /// bridge of Swift's private `_GenericObjCError.nilError`, which Swift
    /// throws when an Objective-C call fails without giving an `NSError`; its
    /// text reads `The operation couldn’t be completed.
    /// (Foundation._GenericObjCError error 0.)`.
    ///
    /// On Core AI 1.0.0b3 / macOS 27.3, once macOS has purged a specialized
    /// model's Neural Engine program, every engine load fails with it (aned
    /// logs `isPreCompiledModel=1, existsInCache=0, errno=2`) and Core AI
    /// never respecializes; `compile` clears the asset's entry and loads once
    /// more. Core AI's own load failures carry their own errors (for example
    /// `com.apple.CoreAI` Code=54, or a KernelError), so they never match. Any
    /// other Objective-C failure without an `NSError` inside an engine load
    /// would match too; that costs one entry clear and one more load, never a
    /// refusal.
    public static func isPurgedSpecialization(_ error: any Error) -> Bool {
        let ns = error as NSError
        return ns.domain == "Foundation._GenericObjCError" && ns.code == 0
    }

    /// Clears `asset`'s compiled entry under `cacheRoot` for this process's
    /// name (the install's exact-path rule, `CoreAICompiledCache`) and returns
    /// the number of entries removed. A clear that fails is logged as a fault
    /// naming `subject` (what left the entry: the refused compile, the purged
    /// specialization) and counts 0; the caller goes on either way.
    @discardableResult
    static func clearEntry(of asset: URL, cacheRoot: URL, subject: String) -> Int {
        do {
            return try CoreAICompiledCache.clear(entryNames: CoreAICompiledCache.entryNames(inPackage: asset),
                root: cacheRoot, processNames: [ProcessInfo.processInfo.processName]).count
        } catch {
            Logger(subsystem: MootProductIdentity.Logging.subsystem, category: "CorpusKitProviders")
                .fault("\(subject, privacy: .public) of \(asset.path, privacy: .public) left a cache entry that could not be removed: \(String(describing: error), privacy: .public)")
            return 0
        }
    }
}
#endif
