import FactExtractionKit
import Foundation

/// A float32 safetensors file, read strictly: the Bonsai judges' adapter
/// (`adapter.safetensors`) and answer rows (`answer_rows.safetensors`) in a
/// judge package. The bytes come from a package file whose SHA-256 the
/// manifest pins, but the reader still trusts nothing in them.
///
/// Format: an 8-byte little-endian header length N, N bytes of a JSON object,
/// then the data buffer. Each header entry other than `__metadata__` (a map of
/// strings, ignored) is `{"dtype", "shape", "data_offsets": [begin, end]}`
/// with offsets into the data buffer. Refused, with a reason: a header that
/// does not fit the file or exceeds 100 MB, a header that is not that object,
/// a dtype other than `F32`, a negative or overflowing shape, a value that is
/// not finite, offsets whose span is not exactly the shape's bytes, and
/// offsets that do not tile the data buffer from 0 to its end with neither
/// gap nor overlap (the safetensors rule, so no byte is read twice or left
/// unread).
struct SafetensorsFile: Sendable {
    /// One tensor's shape and its values, row-major.
    struct Tensor: Sendable, Equatable {
        let shape: [Int]
        let values: [Float]
    }

    let tensors: [String: Tensor]

    /// The largest header this reader accepts. The judges' headers are a few
    /// kilobytes; the cap only stops a hostile length from allocating memory.
    static let maximumHeaderBytes = 100 * 1024 * 1024

    /// Reads and checks the file at `url`; `what` names it in a refusal.
    ///
    /// - Throws: `FactExtractionError.invalidRequest` for any rule above.
    init(contentsOf url: URL, what: String) throws {
        let data: Data
        do { data = try Data(contentsOf: url, options: .alwaysMapped) }
        catch { throw FactExtractionError.invalidRequest("\(what) is unreadable") }
        try self.init(data: data, what: what)
    }

    /// Reads and checks the bytes of a safetensors file.
    ///
    /// - Throws: `FactExtractionError.invalidRequest` for any rule above.
    init(data: Data, what: String) throws {
        func refuse(_ reason: String) -> FactExtractionError { .invalidRequest("\(what): \(reason)") }
        guard data.count >= 8 else { throw refuse("shorter than its header length") }
        let length = data.prefix(8).enumerated().reduce(UInt64(0)) { $0 | UInt64($1.element) << (8 * UInt64($1.offset)) }
        guard length <= UInt64(Self.maximumHeaderBytes), length <= UInt64(data.count - 8) else {
            throw refuse("header length exceeds the file")
        }
        // Every offset below counts from the file's first byte, whatever the Data's own start index.
        let headerEnd = 8 + Int(length)
        let start = data.startIndex
        guard let header = try? JSONSerialization.jsonObject(with: data.subdata(in: start + 8..<start + headerEnd)) as? [String: Any] else {
            throw refuse("header is not a JSON object")
        }
        // The data buffer is read in place (offsets from `headerEnd`), so a mapped file is never copied whole.
        let bufferCount = data.count - headerEnd
        var spans: [(begin: Int, end: Int, name: String, shape: [Int])] = []
        for (name, raw) in header {
            if name == "__metadata__" {
                guard raw is [String: String] else { throw refuse("__metadata__ is not a map of strings") }
                continue
            }
            guard let entry = raw as? [String: Any], let dtype = entry["dtype"] as? String,
                  let shape = Self.integers(entry["shape"]), let offsets = Self.integers(entry["data_offsets"]),
                  offsets.count == 2 else { throw refuse("tensor \(name) has an invalid entry") }
            guard dtype == "F32" else { throw refuse("tensor \(name) is \(dtype), not F32") }
            var count = 1
            for dimension in shape {
                guard dimension >= 0 else { throw refuse("tensor \(name) has a negative dimension") }
                let (product, overflow) = count.multipliedReportingOverflow(by: dimension)
                guard !overflow else { throw refuse("tensor \(name) is too large") }
                count = product
            }
            let (bytes, overflow) = count.multipliedReportingOverflow(by: MemoryLayout<Float>.size)
            guard !overflow, offsets[0] >= 0, offsets[1] >= offsets[0], offsets[1] - offsets[0] == bytes else {
                throw refuse("tensor \(name) offsets do not match its shape")
            }
            spans.append((offsets[0], offsets[1], name, shape))
        }
        spans.sort { ($0.begin, $0.end) < ($1.begin, $1.end) }
        var cursor = 0
        for span in spans {
            guard span.begin == cursor else { throw refuse("tensor data has a gap or an overlap at \(span.name)") }
            cursor = span.end
        }
        guard cursor == bufferCount else { throw refuse("tensor data does not end at the file's end") }
        var tensors: [String: Tensor] = [:]
        for span in spans {
            let count = (span.end - span.begin) / MemoryLayout<Float>.size
            // Little-endian float32, read byte-wise so no alignment is assumed.
            let values: [Float] = data.withUnsafeBytes { raw in
                (0..<count).map { index in
                    Float(bitPattern: raw.loadUnaligned(fromByteOffset: headerEnd + span.begin + index * 4, as: UInt32.self).littleEndian)
                }
            }
            // A judge's weights are finite; a NaN or infinity would only surface later as a score the stage refuses.
            guard values.allSatisfy(\.isFinite) else { throw refuse("tensor \(span.name) holds a value that is not finite") }
            tensors[span.name] = Tensor(shape: span.shape, values: values)
        }
        self.tensors = tensors
    }

    /// A JSON array of integers, or nil. `JSONSerialization` bridges `true` to
    /// an `NSNumber` that `as? Int` reads as 1, so booleans are refused by type.
    static func integers(_ raw: Any?) -> [Int]? {
        guard let array = raw as? [Any] else { return nil }
        var out: [Int] = []
        for element in array {
            guard let number = element as? NSNumber, CFGetTypeID(number) != CFBooleanGetTypeID(),
                  let value = element as? Int else { return nil }
            out.append(value)
        }
        return out
    }
}
