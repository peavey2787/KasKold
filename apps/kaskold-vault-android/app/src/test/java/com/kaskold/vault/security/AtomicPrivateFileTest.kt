package com.kaskold.vault.security

import java.io.File
import java.io.IOException
import org.junit.Assert.assertArrayEquals
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertThrows
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder

class AtomicPrivateFileTest {
    @get:Rule
    val folder = TemporaryFolder()

    private fun sealedWallets() = AtomicPrivateFile(File(folder.root, "sealed.bin"))

    private fun interruptedCopy() = File(folder.root, "sealed.bin.pending")

    @Test
    fun aWriteReplacesTheWholeFileAndLeavesNoOtherCopy() {
        val file = sealedWallets()
        assertNull(file.readOrNull())
        file.write(byteArrayOf(1, 2, 3, 4))
        file.write(byteArrayOf(9, 8))
        assertArrayEquals(byteArrayOf(9, 8), file.readOrNull())
        assertEquals(listOf("sealed.bin"), folder.root.list()?.toList())
    }

    @Test
    fun aWriteThatCannotFinishThrowsAndKeepsThePreviousFile() {
        val file = sealedWallets()
        file.write(byteArrayOf(1, 2, 3))
        // A directory where the new copy must go makes the write fail before the swap.
        interruptedCopy().mkdir()
        assertThrows(IOException::class.java) { file.write(byteArrayOf(7)) }
        assertArrayEquals(byteArrayOf(1, 2, 3), file.readOrNull())
        assertEquals(listOf("sealed.bin"), folder.root.list()?.toList())
    }

    @Test
    fun aCopyLeftByAnInterruptedWriteIsNeverRead() {
        val file = sealedWallets()
        file.write(byteArrayOf(5))
        interruptedCopy().writeBytes(byteArrayOf(6))
        assertArrayEquals(byteArrayOf(5), file.readOrNull())
        file.write(byteArrayOf(7))
        assertArrayEquals(byteArrayOf(7), file.readOrNull())
        assertEquals(listOf("sealed.bin"), folder.root.list()?.toList())
    }

    @Test
    fun deleteRemovesTheFileAndAnyInterruptedCopy() {
        val file = sealedWallets()
        file.write(byteArrayOf(5))
        interruptedCopy().writeBytes(byteArrayOf(6))
        file.delete()
        assertNull(file.readOrNull())
        assertEquals(emptyList<String>(), folder.root.list()?.toList())
    }
}
