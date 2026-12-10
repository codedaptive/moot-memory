import FactExtractionKitProviders
import Foundation
import ModelRuntimeKit

/// The activation step of a shipped judge package: the runtime descriptor the
/// judge activates with, checked against the package's own
/// `export-receipt.json` (FACTEXTRACTIONKIT_SPEC § Measured-peak receipts).
enum JudgeActivation {
    /// The receipt's peak, decoded here rather than through
    /// `ModelPackageReceipt`, the reader the descriptor itself uses.
    private struct Receipt: Decodable {
        let measuredPeakBytes: Int64
        enum CodingKeys: String, CodingKey { case measuredPeakBytes = "measured_peak_bytes" }
    }

    /// Checks that `FactJudgeRuntime.descriptor(package:)` does not throw,
    /// that its `estimatedPeakBytes` equals the receipt's
    /// `measured_peak_bytes`, and that it is at least `installedBytes`.
    ///
    /// - Returns: the descriptor, after printing its figures.
    /// - Throws: `JudgeValidationFailure` naming `name` and the failed check
    ///   (for a descriptor failure, its `RuntimeFailure` case); an unreadable
    ///   or undecodable receipt throws its own read or decode error.
    static func check(_ package: FactJudgePackage, name: String) throws -> ModelPackageDescriptor {
        let descriptor: ModelPackageDescriptor
        do {
            descriptor = try FactJudgeRuntime.descriptor(package: package)
        } catch let failure as RuntimeFailure {
            throw JudgeValidationFailure("\(name): activation descriptor threw RuntimeFailure.\(failure)")
        } catch {
            throw JudgeValidationFailure("\(name): activation descriptor threw \(error)")
        }
        let receiptURL = package.directory.appendingPathComponent("export-receipt.json")
        let measured = try JSONDecoder().decode(Receipt.self, from: Data(contentsOf: receiptURL)).measuredPeakBytes
        guard descriptor.estimatedPeakBytes == measured else {
            throw JudgeValidationFailure("\(name): activation estimatedPeakBytes \(descriptor.estimatedPeakBytes) "
                + "differs from receipt measured_peak_bytes \(measured)")
        }
        guard descriptor.estimatedPeakBytes >= descriptor.installedBytes else {
            throw JudgeValidationFailure("\(name): activation estimatedPeakBytes \(descriptor.estimatedPeakBytes) "
                + "is below installedBytes \(descriptor.installedBytes)")
        }
        print("\(name): activation estimatedPeakBytes \(descriptor.estimatedPeakBytes) "
            + "receipt measured_peak_bytes \(measured) installedBytes \(descriptor.installedBytes)")
        return descriptor
    }
}
