#!/usr/bin/env python3
"""Behavior tests for the host-side QEMU marker runner."""

from pathlib import Path
from typing import Any
from unittest import mock
import importlib.util
import io
import os
import queue
import subprocess
import sys
import tempfile
import unittest

ROOT = Path(__file__).resolve().parents[4]
RUNNER = ROOT / "qa/checks/firmware/qemu/run.py"


def _load_runner() -> Any:
    spec = importlib.util.spec_from_file_location("kaskold_qemu_runner", RUNNER)
    assert spec and spec.loader
    module = importlib.util.module_from_spec(spec)
    with mock.patch.dict(sys.modules, {"kaskold_qemu_runner": module}):
        spec.loader.exec_module(module)
    return module


@unittest.skipUnless(os.name == "posix", "QEMU fake guest fixture is POSIX-specific")
class QemuRunnerTests(unittest.TestCase):
    def make_guest(self, directory: Path, output: str, status: int = 0) -> Path:
        guest = directory / "qemu-system-xtensa"
        guest.write_text(
            "#!/bin/sh\n"
            f"cat <<'EOF'\n{output}\nEOF\n"
            f"exit {status}\n"
        )
        guest.chmod(0o755)
        return guest

    def run_guest(self, output: str, status: int = 0) -> subprocess.CompletedProcess[str]:
        with tempfile.TemporaryDirectory() as temporary:
            directory = Path(temporary)
            guest = self.make_guest(directory, output, status)
            image = directory / "flash.bin"
            image.write_bytes(b"flash")
            return subprocess.run(
                [
                    "python3",
                    str(RUNNER),
                    "--qemu",
                    str(guest),
                    "--image",
                    str(image),
                    "--timeout",
                    "2",
                ],
                cwd=ROOT,
                check=False,
                capture_output=True,
                text=True,
            )

    def test_pass_requires_all_guest_markers(self) -> None:
        completed = self.run_guest(
            "Board: ESP32-S3 QEMU\n"
            "KASKOLD_QEMU_TESTS_BEGIN\n"
            "KASKOLD_QEMU_UART_PROBE\n"
            "KASKOLD_QEMU_TESTS_PASS"
        )
        self.assertEqual(completed.returncode, 0, completed.stderr)
        self.assertIn("PASS: ESP32-S3 QEMU hardware tests completed", completed.stdout)

    def test_guest_failure_marker_fails_host(self) -> None:
        completed = self.run_guest(
            "Board: ESP32-S3 QEMU\n"
            "KASKOLD_QEMU_TESTS_BEGIN\n"
            "KASKOLD_QEMU_TESTS_FAIL"
        )
        self.assertEqual(completed.returncode, 1)
        self.assertIn("guest QEMU hardware tests failed", completed.stderr)

    def test_guest_panic_fails_host_even_if_a_later_boot_passes(self) -> None:
        completed = self.run_guest(
            "Board: ESP32-S3 QEMU\n"
            "KASKOLD_QEMU_TESTS_BEGIN\n"
            "KASKOLD_PANIC at src/qemu/tests.rs:42\n"
            "Board: ESP32-S3 QEMU\n"
            "KASKOLD_QEMU_TESTS_BEGIN\n"
            "KASKOLD_QEMU_UART_PROBE\n"
            "KASKOLD_QEMU_TESTS_PASS"
        )
        self.assertEqual(completed.returncode, 1)
        self.assertIn("guest firmware panicked and reset", completed.stderr)

    def test_pass_without_uart_probe_is_rejected(self) -> None:
        completed = self.run_guest(
            "Board: ESP32-S3 QEMU\n"
            "KASKOLD_QEMU_TESTS_BEGIN\n"
            "KASKOLD_QEMU_TESTS_PASS"
        )
        self.assertEqual(completed.returncode, 1)
        self.assertIn("KASKOLD_QEMU_UART_PROBE", completed.stderr)

    def test_emulator_warning_fails_host_even_if_the_guest_passes(self) -> None:
        completed = self.run_guest(
            "qemu-system-xtensa: warning: global timer.esp32c3.timg.wdt_disable has invalid class name\n"
            "Board: ESP32-S3 QEMU\n"
            "KASKOLD_QEMU_TESTS_BEGIN\n"
            "KASKOLD_QEMU_UART_PROBE\n"
            "KASKOLD_QEMU_TESTS_PASS"
        )
        self.assertEqual(completed.returncode, 1)
        self.assertIn("QEMU warned: qemu-system-xtensa: warning: global", completed.stderr)
        self.assertNotIn("PASS: ESP32-S3 QEMU hardware tests completed", completed.stdout)


class EmulatorWarningTests(unittest.TestCase):
    """QEMU warnings fail the run on every host, not only where the fake guest runs."""

    def record(self, *chunks: bytes) -> tuple[int | None, str]:
        runner = _load_runner()
        exited = mock.Mock(**{"poll.return_value": 0})
        session = runner._GuestSession(process=exited, output_queue=queue.Queue())
        with (
            mock.patch("sys.stdout", io.TextIOWrapper(io.BytesIO())),
            mock.patch("sys.stderr", new_callable=io.StringIO) as errors,
        ):
            for chunk in chunks:
                runner._record_chunk(session, chunk)
            return runner._guest_failure_code(session), errors.getvalue()

    def test_a_warning_split_across_reads_fails_the_run(self) -> None:
        code, errors = self.record(
            rb"C:\qemu\bin\qemu-system-xtensa.exe: war",
            b"ning: global timer.esp32c3.timg.wdt_disable has invalid class name\r\nBoard: ESP32-S3 QEMU\n",
        )
        self.assertEqual(code, 1)
        self.assertIn("QEMU warned: qemu-system-xtensa.exe: warning: global timer.esp32c3.timg.wdt_disable", errors)
        self.assertNotIn("Board:", errors)

    def test_guest_output_that_mentions_a_warning_is_not_an_emulator_warning(self) -> None:
        code, errors = self.record(b"Board: ESP32-S3 QEMU\nKasKold: warning: battery reading unavailable\n")
        self.assertIsNone(code)
        self.assertEqual(errors, "")


if __name__ == "__main__":
    unittest.main()
