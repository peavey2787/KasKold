package com.kaskold.vault.security

import android.content.Context
import java.io.File

/**
 * The Vault's saved record of the input amounts it signed under, which Rust
 * `vault-runtime` encodes and checks (`input_claims.rs`).
 *
 * A Kaspa signature commits only to the amount of the input it signs, so a
 * computer stating a different amount for one coin in each of two requests
 * could combine the two signatures into a transaction paying a far larger fee
 * than either review showed. The record refuses the second request.
 *
 * Each approval starts from the saved record and returns its response only
 * once the updated record is saved ([AtomicPrivateFile]), so a record lost to
 * a crash never lets a contradicting amount sign. The file holds only tags
 * keyed by each wallet's secret, and erasing saved wallets keeps it.
 */
internal class InputClaimRecord(private val file: AtomicPrivateFile) {
    constructor(context: Context) : this(AtomicPrivateFile(File(context.filesDir, FILE_NAME)))

    /** The signing runtime, which holds the record in memory and checks each request against it. */
    interface Runtime {
        /** Replaces the runtime's record; throws for one no Vault could have saved. */
        fun loadInputClaims(saved: ByteArray)

        /** The runtime's record, encoded for saving. */
        fun inputClaims(): ByteArray

        /** Signs the reviewed request and returns its response frames. */
        fun approve(): List<ByteArray>

        /** Ends the request, discarding its review and any response. */
        fun reject()
    }

    /** The request was ended without releasing its response, so its review is gone too. */
    class RequestEnded(override val message: String, cause: Throwable) : IllegalStateException(message, cause)

    /**
     * Approves the reviewed request from the saved record and returns its
     * response only once the updated record is saved. Throws [RequestEnded]
     * when the request contradicts an amount already signed, or when the
     * record could not be read or saved.
     */
    fun approve(runtime: Runtime): List<ByteArray> {
        keepingRecord(runtime) { file.readOrNull() }?.let { saved -> restore(runtime, saved) }
        val frames = try {
            runtime.approve()
        } catch (error: IllegalStateException) {
            if (error.message?.contains(CONFLICT_MARKER) != true) throw error
            throw ended(runtime, INPUT_CLAIM_CONFLICT, error)
        }
        keepingRecord(runtime) { file.write(runtime.inputClaims()) }
        return frames
    }

    private fun restore(runtime: Runtime, saved: ByteArray) {
        try {
            runtime.loadInputClaims(saved)
        } catch (_: IllegalStateException) {
            // A record no Vault could have saved is replaced by this approval's.
        }
    }

    /** Reads or saves the record, ending the request when that fails. */
    private inline fun <T> keepingRecord(runtime: Runtime, access: () -> T): T =
        try {
            access()
        } catch (error: Exception) {
            throw ended(runtime, RECORD_UNAVAILABLE, error)
        }

    private fun ended(runtime: Runtime, message: String, cause: Throwable): RequestEnded {
        runtime.reject()
        return RequestEnded(message, cause)
    }

    companion object {
        private const val FILE_NAME = "vault-input-claims-v1.bin"
        private const val CONFLICT_MARKER = "InputClaimConflict"

        const val RECORD_UNAVAILABLE =
            "The Vault could not keep its record of signed amounts, so no signature was released. " +
                "Free some storage space, then scan the request again."

        const val INPUT_CLAIM_CONFLICT =
            "Signing refused: this request states a different amount for a coin than a request this Vault " +
                "already signed. A compromised computer could use that to hide a large fee across two signings. " +
                "Do not sign it again; check the computer running Companion."
    }
}
