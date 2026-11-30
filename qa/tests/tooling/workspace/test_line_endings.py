"""The line-ending gate refuses a CRLF working-tree file that .gitattributes checks out as LF."""
from __future__ import annotations

from pathlib import Path
import sys
import unittest

ROOT = Path(__file__).resolve().parents[4]
sys.path.insert(0, str(ROOT / "qa/checks"))

from architecture.core.inventory import line_endings as gate  # noqa: E402


class LineEndingGateTests(unittest.TestCase):
    def test_crlf_worktree_file_with_lf_attribute_is_refused(self) -> None:
        error = gate.violation("i/lf    w/crlf  attr/text=auto eol=lf \tapps/web/css/app.css")
        self.assertEqual(
            error,
            "apps/web/css/app.css has CRLF line endings in the working tree; "
            ".gitattributes checks it out as LF",
        )

    def test_mixed_worktree_file_is_refused(self) -> None:
        self.assertIsNotNone(gate.violation("i/lf    w/mixed attr/text=auto eol=lf \tqa/config/toolchains.env"))

    def test_windows_script_keeps_crlf(self) -> None:
        self.assertIsNone(gate.violation("i/lf    w/crlf  attr/text eol=crlf    \trun-all-windows.cmd"))

    def test_lf_and_binary_and_deleted_files_pass(self) -> None:
        for row in (
            "i/lf    w/lf    attr/text=auto eol=lf \tCHANGELOG.md",
            "i/-text w/-text attr/-text            \tdocs/guide.pdf",
            "i/lf    w/      attr/text=auto eol=lf \tremoved.txt",
        ):
            self.assertIsNone(gate.violation(row), row)


if __name__ == "__main__":
    unittest.main()
