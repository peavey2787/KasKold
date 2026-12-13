#!/usr/bin/env python3
"""Hash-converging firmware builds run the platform's builder and leave the checkout as committed."""

from __future__ import annotations

import importlib.util
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile
import unittest
from unittest import mock

ROOT = Path(__file__).resolve().parents[4]
FIRMWARE_TOOLS = ROOT / "tools/build/firmware"
SPEC = importlib.util.spec_from_file_location("hash_builder", FIRMWARE_TOOLS / "hash_builder.py")
assert SPEC and SPEC.loader
HASH_BUILDER = importlib.util.module_from_spec(SPEC)
sys.modules[SPEC.name] = HASH_BUILDER
SPEC.loader.exec_module(HASH_BUILDER)

COMMITTED = b"pub static EXPECTED_FIRMWARE_HASH: [u8; 32] = [0; 32];\n"
GENERATED = b"pub static EXPECTED_FIRMWARE_HASH: [u8; 32] = [1; 32];\n"
DRIFTED = b"pub static EXPECTED_FIRMWARE_HASH: [u8; 32] = [2; 32];\n"


class PreservedHashSourceTests(unittest.TestCase):
    def test_the_tracked_hash_source_is_the_firmware_crate_file(self) -> None:
        self.assertEqual(HASH_BUILDER.HASH_SOURCE, ROOT / "apps/kaskold-hardware/src/firmware_hash.rs")
        self.assertTrue(HASH_BUILDER.HASH_SOURCE.is_file())

    def test_the_generated_hash_is_readable_inside_and_reverted_after(self) -> None:
        with tempfile.TemporaryDirectory() as temporary:
            source = Path(temporary) / "firmware_hash.rs"
            source.write_bytes(COMMITTED)
            with HASH_BUILDER.preserved_hash_source(source):
                source.write_bytes(GENERATED)
                self.assertEqual(source.read_bytes(), GENERATED)
            self.assertEqual(source.read_bytes(), COMMITTED)

    def test_a_failed_build_still_reverts_the_hash(self) -> None:
        with tempfile.TemporaryDirectory() as temporary:
            source = Path(temporary) / "firmware_hash.rs"
            source.write_bytes(COMMITTED)
            with self.assertRaises(RuntimeError):
                with HASH_BUILDER.preserved_hash_source(source):
                    source.write_bytes(GENERATED)
                    raise RuntimeError("build failed")
            self.assertEqual(source.read_bytes(), COMMITTED)

    def test_an_untouched_hash_source_is_not_rewritten(self) -> None:
        with tempfile.TemporaryDirectory() as temporary:
            source = Path(temporary) / "firmware_hash.rs"
            source.write_bytes(COMMITTED)
            with mock.patch.object(Path, "write_bytes") as write:
                with HASH_BUILDER.preserved_hash_source(source):
                    pass
            write.assert_not_called()


class CommittedHashSourceTests(unittest.TestCase):
    """The restore target is the git index blob, so earlier drift cannot persist."""

    def _indexed_source(self, temporary: str) -> Path:
        git = shutil.which("git")
        self.assertIsNotNone(git, "git is required by the repository QA")
        assert git is not None
        repository = Path(temporary)
        subprocess.run([git, "init", "--quiet", str(repository)], check=True)
        # Mirror the repository attribute, so a host core.autocrlf cannot change the blob.
        (repository / ".gitattributes").write_bytes(b"firmware_hash.rs text eol=lf\n")
        source = repository / "firmware_hash.rs"
        source.write_bytes(COMMITTED)
        subprocess.run([git, "-C", str(repository), "add", source.name], check=True)
        return source

    def test_a_drifted_working_copy_is_restored_to_the_indexed_bytes(self) -> None:
        with tempfile.TemporaryDirectory() as temporary:
            source = self._indexed_source(temporary)
            source.write_bytes(DRIFTED)
            with HASH_BUILDER.preserved_hash_source(source):
                source.write_bytes(GENERATED)
            self.assertEqual(source.read_bytes(), COMMITTED)

    def test_drift_left_untouched_by_the_build_is_still_restored(self) -> None:
        with tempfile.TemporaryDirectory() as temporary:
            source = self._indexed_source(temporary)
            source.write_bytes(DRIFTED)
            with HASH_BUILDER.preserved_hash_source(source):
                pass
            self.assertEqual(source.read_bytes(), COMMITTED)

    def test_an_untracked_file_falls_back_to_its_starting_bytes(self) -> None:
        with tempfile.TemporaryDirectory() as temporary:
            source = Path(temporary) / "firmware_hash.rs"
            source.write_bytes(DRIFTED)
            self.assertEqual(HASH_BUILDER.committed_hash_source(source), DRIFTED)

    def test_without_git_the_starting_bytes_are_the_committed_ones(self) -> None:
        with tempfile.TemporaryDirectory() as temporary:
            source = self._indexed_source(temporary)
            source.write_bytes(DRIFTED)
            with mock.patch.object(HASH_BUILDER.shutil, "which", return_value=None):
                self.assertEqual(HASH_BUILDER.committed_hash_source(source), DRIFTED)

    def test_the_tracked_hash_source_reads_its_committed_placeholder(self) -> None:
        committed = HASH_BUILDER.committed_hash_source(HASH_BUILDER.HASH_SOURCE)
        self.assertIn(b"Auto-generated by tools/gen_hash.rs", committed)
        self.assertIn(b"Signed: false", committed)


class HashBuilderCommandTests(unittest.TestCase):
    def test_posix_runs_the_shell_builder_with_the_board_first(self) -> None:
        command = HASH_BUILDER.hash_builder_command("m5stack", "m5stack-hil", ["--features", "x"], windows=False)
        self.assertEqual(
            command,
            [str(FIRMWARE_TOOLS / "build_with_hash.sh"), "--board", "m5stack", "m5stack-hil", "--features", "x"],
        )

    def test_windows_runs_the_powershell_twin_with_the_label_first(self) -> None:
        with mock.patch.object(HASH_BUILDER.shutil, "which", side_effect=lambda name: "C:/ps/pwsh.exe" if name == "pwsh.exe" else None):
            command = HASH_BUILDER.hash_builder_command("m5stack", "m5stack-hil", ["--features", "x"], windows=True)
        self.assertEqual(command[:6], ["C:/ps/pwsh.exe", "-NoProfile", "-ExecutionPolicy", "Bypass", "-File", str(FIRMWARE_TOOLS / "build_with_hash.ps1")])
        self.assertEqual(command[6:], ["m5stack-hil", "-Board", "m5stack", "--features", "x"])

    def test_windows_without_powershell_is_refused(self) -> None:
        with mock.patch.object(HASH_BUILDER.shutil, "which", return_value=None):
            with self.assertRaisesRegex(RuntimeError, "PowerShell is required"):
                HASH_BUILDER.hash_builder_command("m5stack", "m5stack-hil", [], windows=True)


if __name__ == "__main__":
    unittest.main()
