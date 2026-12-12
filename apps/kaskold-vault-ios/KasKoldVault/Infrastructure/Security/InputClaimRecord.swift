import Foundation

/// The Vault's saved record of the input amounts it signed under, which Rust
/// `vault-runtime` encodes and checks (`input_claims.rs`).
///
/// A Kaspa signature commits only to the amount of the input it signs, so a
/// computer stating a different amount for one coin in each of two requests
/// could combine the two signatures into a transaction paying a far larger fee
/// than either review showed. The record refuses the second request.
///
/// Each approval starts from the saved record and returns its response only
/// once the updated record is saved, so a record lost to a crash never lets a
/// contradicting amount sign. The file holds only tags keyed by each wallet's
/// secret, and erasing saved wallets keeps it.
final class InputClaimRecord {
    private let fileName = "vault-input-claims-v1.bin"
    private static let conflictMarker = "InputClaimConflict"

    /// Approves the reviewed request from the saved record and returns its
    /// response only once the updated record is saved. Ends the request and
    /// throws `InputClaimRecordError` when the request contradicts an amount
    /// already signed, or when the record could not be read or saved.
    func approve(_ runtime: VaultRuntimeBridge) throws -> [Data] {
        if var saved = try keepingRecord(runtime, { try read() }) {
            // A record no Vault could have saved is replaced by this approval's.
            _ = try? runtime.workflowTextWithBytes("load_input_claims", data: &saved)
        }
        let frames: [Data]
        do {
            frames = try runtime.approve()
        } catch VaultBridgeError.native(let message) where message.contains(Self.conflictMarker) {
            throw ended(runtime, .conflict)
        }
        try keepingRecord(runtime, { try save(runtime) })
        return frames
    }

    /// Reads or saves the record, ending the request when that fails.
    private func keepingRecord<T>(_ runtime: VaultRuntimeBridge, _ access: () throws -> T) throws -> T {
        do {
            return try access()
        } catch {
            throw ended(runtime, .unavailable)
        }
    }

    private func ended(_ runtime: VaultRuntimeBridge, _ error: InputClaimRecordError) -> InputClaimRecordError {
        runtime.reject()
        return error
    }

    private func read() throws -> Data? {
        let url = try VaultStorageDirectory.url(for: fileName)
        guard FileManager.default.fileExists(atPath: url.path) else { return nil }
        return try Data(contentsOf: url)
    }

    private func save(_ runtime: VaultRuntimeBridge) throws {
        var none = Data()
        let record = try runtime.workflowBytes("input_claims", data: &none)
        try record.write(to: VaultStorageDirectory.url(for: fileName), options: [.atomic, .completeFileProtection])
    }
}

enum InputClaimRecordError: LocalizedError {
    case conflict
    case unavailable

    var errorDescription: String? {
        switch self {
        case .conflict:
            "Signing refused: this request states a different amount for a coin than a request this Vault "
                + "already signed. A compromised computer could use that to hide a large fee across two signings. "
                + "Do not sign it again; check the computer running Companion."
        case .unavailable:
            "The Vault could not keep its record of signed amounts, so no signature was released. "
                + "Free some storage space, then scan the request again."
        }
    }
}
