package com.kaskold.vault.security

import android.content.Context
import java.io.File

/**
 * Persists only the authenticated ciphertext produced by Rust `vault-runtime`.
 *
 * No mnemonic, seed, xprv, or other wallet secret is accepted by this class.
 * The Rust custody boundary encrypts wallet custody state before it reaches Kotlin. The
 * platform wrapping key used for that operation is managed separately by
 * [VaultWrappingKeyStore]. Every saved wallet lives in this one file, so it is
 * only ever replaced whole ([AtomicPrivateFile]).
 */
class VaultBlobStore(context: Context) {
    private val file = AtomicPrivateFile(File(context.filesDir, "vault-sealed-wallet-v1.bin"))

    fun writeSealedWallet(sealedWallet: ByteArray) {
        require(isInventory(sealedWallet) || isCurrent(sealedWallet)) { "invalid sealed Vault wallet container" }
        file.write(sealedWallet)
    }

    fun readSealedWallet(): ByteArray? {
        val sealedWallet = file.readOrNull() ?: return null
        require(isInventory(sealedWallet) || isCurrent(sealedWallet)) { "invalid sealed Vault wallet container" }
        return sealedWallet
    }

    fun delete() {
        file.delete()
    }

    private companion object {
        val INVENTORY_MAGIC = byteArrayOf('K'.code.toByte(), 'V'.code.toByte(), 'I'.code.toByte(), '1'.code.toByte())
        const val MIN_INVENTORY_LENGTH = 128
        const val MAX_INVENTORY_LENGTH = 4096
        val CURRENT_MAGIC = byteArrayOf('K'.code.toByte(), 'H'.code.toByte(), 'V'.code.toByte(), '3'.code.toByte())
        const val CURRENT_SEALED_WALLET_LENGTH = 216

        fun isInventory(value: ByteArray): Boolean =
            value.size in MIN_INVENTORY_LENGTH..MAX_INVENTORY_LENGTH && value.copyOfRange(0, 4).contentEquals(INVENTORY_MAGIC)

        fun isCurrent(value: ByteArray): Boolean =
            value.size == CURRENT_SEALED_WALLET_LENGTH && value.copyOfRange(0, 4).contentEquals(CURRENT_MAGIC)
    }
}
