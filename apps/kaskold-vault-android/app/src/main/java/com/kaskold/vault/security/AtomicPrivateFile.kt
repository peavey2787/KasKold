package com.kaskold.vault.security

import java.io.File
import java.io.FileOutputStream
import java.nio.file.Files
import java.nio.file.StandardCopyOption

/**
 * An app-private file that is only ever replaced whole.
 *
 * A write goes to a sibling file, is synced to storage, and then takes the
 * file's place by an atomic rename. A crash, a killed process, or a power loss
 * leaves the previous file or the new one, never a torn copy of the sealed
 * wallets or of the wrapping key that opens them. A write that cannot finish
 * throws and leaves the previous file in place.
 */
internal class AtomicPrivateFile(private val target: File) {
    private val pending = File(target.parentFile, "${target.name}.pending")

    fun readOrNull(): ByteArray? = if (target.isFile) target.readBytes() else null

    fun write(bytes: ByteArray) {
        try {
            FileOutputStream(pending).use { output ->
                output.write(bytes)
                output.fd.sync()
            }
            Files.move(pending.toPath(), target.toPath(), StandardCopyOption.ATOMIC_MOVE)
        } finally {
            pending.delete()
        }
    }

    /** Removes the file and any copy an interrupted write left behind. */
    fun delete() {
        pending.delete()
        target.delete()
    }
}
