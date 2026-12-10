#if canImport(Darwin)
import Darwin
import Foundation

/// The removal half of `CoreAICompiledCache`: the rule its type comment states.
extension CoreAICompiledCache {
    /// Remove the cache entries of every asset under `package` from `root`,
    /// under each OS-version directory and each of `processNames`; returns
    /// the entries removed. Only a root that does not exist holds nothing; a
    /// root that is a link or a file is refused.
    /// A version or process directory that is not a real directory (a
    /// symbolic link, a file) is skipped, so nothing outside `root` is
    /// reached; an entry is looked up without following a link.
    ///
    /// - Throws: `ClearError` when the package or a cache directory cannot be
    ///   read, or the file system's error when an entry cannot be removed.
    @discardableResult
    public static func clear(package: URL, root: URL = defaultRoot,
                             processNames: [String] = productProcessNames) throws -> [URL] {
        try clear(entryNames: entryNames(inPackage: package), root: root, processNames: processNames)
    }

    /// Remove the entries `names` from `root`, by the rule `clear(package:)`
    /// states; returns the entries removed.
    ///
    /// - Throws: `ClearError` for a name that is not an entry name, or a
    ///   process name that is not one path component (each checked here, where
    ///   the paths are built, so no caller can reach outside `root`), or as
    ///   `clear(package:)`.
    @discardableResult
    public static func clear(entryNames names: [String], root: URL = defaultRoot,
                             processNames: [String] = productProcessNames) throws -> [URL] {
        guard names.allSatisfy(isEntryName) else { throw ClearError(description: "not a compiled cache entry name") }
        guard processNames.allSatisfy(isProcessName) else { throw ClearError(description: "not a process name") }
        guard !names.isEmpty, try exists(root) else { return [] }
        // A linked root would move every removal somewhere else: refuse it, naming why.
        guard try isRealDirectory(root) else {
            throw ClearError(description: "\(root.path) is not a real directory (a symbolic link or a file); "
                + "the compiled Core AI cache must be a directory itself")
        }
        let versions: [URL]
        do { versions = try FileManager.default.contentsOfDirectory(at: root, includingPropertiesForKeys: nil) }
        catch { throw ClearError(description: "cannot read \(root.path): \(error.localizedDescription)") }
        var removed: [URL] = []
        for version in versions.sorted(by: { $0.path < $1.path }) where try isRealDirectory(version) {
            for process in processNames {
                let directory = version.appendingPathComponent(process)
                guard try isRealDirectory(directory) else { continue }
                for name in names {
                    let entry = directory.appendingPathComponent(name)
                    guard try exists(entry) else { continue }
                    try FileManager.default.removeItem(at: entry)
                    removed.append(entry)
                }
            }
        }
        return removed
    }

    /// Whether `url` exists, its last component not followed (`lstat`); only
    /// "no such file" is absence, any other failure throws.
    private static func exists(_ url: URL) throws -> Bool {
        var status = stat()
        if lstat(url.path, &status) == 0 { return true }
        // errno is read once, at once: anything after lstat may overwrite it.
        let code = errno
        if code == ENOENT { return false }
        throw ClearError(description: "cannot look up \(url.path) (errno \(code))")
    }

    /// Whether `url` is a directory itself, not a link to one.
    private static func isRealDirectory(_ url: URL) throws -> Bool {
        var status = stat()
        if lstat(url.path, &status) != 0 {
            let code = errno
            if code == ENOENT { return false }
            throw ClearError(description: "cannot look up \(url.path) (errno \(code))")
        }
        return status.st_mode & S_IFMT == S_IFDIR
    }
}
#endif
