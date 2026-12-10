import FactExtractionKit
import Foundation
import ModelRuntimeKit

/// The prompt grammar rules both ports share (Rust: `gliclass_runtime.rs`).
public enum GliclassPrompt {
    /// Strings the prompt grammar owns. Any of them in source or label text is
    /// refused; anything else, plain `<<` included, is ordinary text.
    public static let reservedMarkers = ["<<LABEL>>", "<<SEP>>", "[CLS]", "[SEP]"]
    /// Windows are refused beyond this many, never silently truncated.
    public static let maximumWindows = 32

    /// The first reserved marker `text` holds, compared on Unicode scalars (as
    /// Rust compares bytes), so a combining mark after a marker does not hide it.
    public static func reservedMarker(in text: String) -> String? {
        let scalars = Array(text.unicodeScalars)
        return reservedMarkers.first { marker in
            let needle = Array(marker.unicodeScalars)
            guard scalars.count >= needle.count else { return false }
            return (0...(scalars.count - needle.count)).contains { start in
                scalars[start..<(start + needle.count)].elementsEqual(needle)
            }
        }
    }

    /// Splits prompt ids into windows of at most `limit` ids, as Rust
    /// `classification_windows_for` does: the ids up to and including
    /// `<<SEP>>` and the trailing special ids go into every window; the source
    /// ids between them are cut into slices of `capacity = limit - overhead`
    /// that overlap by `min(32, capacity / 4)`. A prompt that fits is one
    /// window, unchanged.
    ///
    /// - Throws: `RuntimeFailure.inferenceFailed` when the ids and mask differ
    ///   in length or `<<SEP>>` is absent; `RuntimeFailure.resourceDenied` when
    ///   no source id fits beside the label block or the source needs more than
    ///   `maximumWindows` windows.
    public static func windows(ids: [Int32], specialMask: [Bool], limit: Int) throws -> [[Int32]] {
        guard ids.count == specialMask.count,
              let marker = ids.firstIndex(of: GliclassPromptEncoder.textTokenID) else { throw RuntimeFailure.inferenceFailed }
        let start = marker + 1
        var end = ids.count
        while end > start && specialMask[end - 1] { end -= 1 }
        let overhead = start + ids.count - end
        let capacity = limit - overhead
        guard capacity > 0 else { throw RuntimeFailure.resourceDenied }
        if ids.count <= limit { return [ids] }
        let overlap = min(32, capacity / 4), stride = capacity - overlap
        guard end - start <= capacity + stride * (maximumWindows - 1) else { throw RuntimeFailure.resourceDenied }
        var windows: [[Int32]] = [], cursor = start
        while cursor < end {
            let stop = min(cursor + capacity, end)
            windows.append(Array(ids[..<start]) + Array(ids[cursor..<stop]) + Array(ids[end...]))
            if stop == end { break }
            cursor = stop - overlap
        }
        return windows
    }

    /// The window with its label pooling spans and `<<SEP>>` position.
    ///
    /// - Throws: `RuntimeFailure.inferenceFailed` when `<<SEP>>` is absent,
    ///   the `<<LABEL>>` count differs from `labelCount`, or a span is empty.
    public static func window(_ ids: [Int32], labelCount: Int) throws -> GliclassWindow {
        guard let separator = ids.firstIndex(of: GliclassPromptEncoder.textTokenID) else { throw RuntimeFailure.inferenceFailed }
        let starts = ids.indices.filter { ids[$0] == GliclassPromptEncoder.labelTokenID }
        guard starts.count == labelCount else { throw RuntimeFailure.inferenceFailed }
        let spans = try starts.indices.map { n -> Range<Int> in
            let end = n + 1 < starts.count ? starts[n + 1] : ids.count
            guard end > starts[n] else { throw RuntimeFailure.inferenceFailed }
            return starts[n]..<end
        }
        return GliclassWindow(ids: ids, labelSpans: spans, separator: separator)
    }
}
