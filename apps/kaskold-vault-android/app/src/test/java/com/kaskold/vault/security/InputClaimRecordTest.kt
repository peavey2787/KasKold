package com.kaskold.vault.security

import java.io.File
import org.junit.Assert.assertArrayEquals
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertSame
import org.junit.Assert.assertThrows
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder

class InputClaimRecordTest {
    @get:Rule
    val folder = TemporaryFolder()

    private fun savedRecord() = AtomicPrivateFile(File(folder.root, "claims.bin"))

    /** A runtime that logs each call, signs with [signing], and holds the record `7, 7`. */
    private class LoggingRuntime(
        private val signing: () -> List<ByteArray> = { listOf(byteArrayOf(42)) },
        private val loading: (ByteArray) -> Unit = {},
    ) : InputClaimRecord.Runtime {
        val calls = mutableListOf<String>()

        override fun loadInputClaims(saved: ByteArray) {
            calls += "load ${saved.toList()}"
            loading(saved)
        }

        override fun inputClaims(): ByteArray {
            calls += "record"
            return byteArrayOf(7, 7)
        }

        override fun approve(): List<ByteArray> {
            calls += "approve"
            return signing()
        }

        override fun reject() {
            calls += "reject"
        }
    }

    @Test
    fun anApprovalReturnsItsResponseOnlyOnceTheRecordIsSaved() {
        val record = savedRecord()
        val runtime = LoggingRuntime()
        val frames = InputClaimRecord(record).approve(runtime)
        assertArrayEquals(byteArrayOf(42), frames.single())
        assertEquals(listOf("approve", "record"), runtime.calls)
        assertArrayEquals(byteArrayOf(7, 7), record.readOrNull())
    }

    @Test
    fun eachApprovalStartsFromTheSavedRecord() {
        val record = savedRecord()
        record.write(byteArrayOf(9, 9))
        val runtime = LoggingRuntime()
        InputClaimRecord(record).approve(runtime)
        assertEquals(listOf("load [9, 9]", "approve", "record"), runtime.calls)
    }

    @Test
    fun aRecordNoVaultCouldHaveSavedIsReplacedWithoutBlockingSigning() {
        val record = savedRecord()
        record.write(byteArrayOf(1))
        val runtime = LoggingRuntime(loading = { throw IllegalStateException("InvalidInputClaims") })
        InputClaimRecord(record).approve(runtime)
        assertEquals(listOf("load [1]", "approve", "record"), runtime.calls)
        assertArrayEquals(byteArrayOf(7, 7), record.readOrNull())
    }

    @Test
    fun aRecordThatCannotBeSavedWithdrawsTheResponse() {
        val record = savedRecord()
        // A directory where the new copy must go makes the save fail.
        File(folder.root, "claims.bin.pending").mkdir()
        val runtime = LoggingRuntime()
        val ended = assertThrows(InputClaimRecord.RequestEnded::class.java) {
            InputClaimRecord(record).approve(runtime)
        }
        assertEquals(InputClaimRecord.RECORD_UNAVAILABLE, ended.message)
        assertEquals(listOf("approve", "record", "reject"), runtime.calls)
        assertNull(record.readOrNull())
    }

    @Test
    fun aContradictingAmountEndsTheRequestWithItsExplanation() {
        val record = savedRecord()
        val runtime = LoggingRuntime(signing = {
            throw IllegalStateException("Custody(InputClaimConflict(ClaimConflict { input_index: 0 }))")
        })
        val ended = assertThrows(InputClaimRecord.RequestEnded::class.java) {
            InputClaimRecord(record).approve(runtime)
        }
        assertEquals(InputClaimRecord.INPUT_CLAIM_CONFLICT, ended.message)
        assertEquals(listOf("approve", "reject"), runtime.calls)
        assertNull(record.readOrNull())
    }

    @Test
    fun anyOtherFailureKeepsTheReviewAndItsOwnError() {
        val locked = IllegalStateException("Locked")
        val runtime = LoggingRuntime(signing = { throw locked })
        val thrown = assertThrows(IllegalStateException::class.java) {
            InputClaimRecord(savedRecord()).approve(runtime)
        }
        assertSame(locked, thrown)
        assertEquals(listOf("approve"), runtime.calls)
    }
}
