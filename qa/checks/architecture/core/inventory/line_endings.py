"""Working-tree line-ending gate.

`.gitattributes` checks every text file out as LF; only `.ps1` and `.cmd` keep
CRLF. The Docker release build and the shell, env and Make inputs read the
working-tree bytes, so a tracked file rewritten with CRLF (Python's
`write_text` does that on Windows unless told `newline="\\n"`) makes a Windows
build differ from a Linux one. The working tree must match the attributes.
"""

from __future__ import annotations

from pathlib import Path
import subprocess

CRLF_WORKTREE = frozenset({"w/crlf", "w/mixed"})


def _eol_rows(root: Path) -> list[str]:
    result = subprocess.run(
        ["git", "ls-files", "--eol", "-z"], cwd=root, check=True, capture_output=True
    )
    return [row for row in result.stdout.decode("utf-8").split("\0") if row]


def violation(row: str) -> str | None:
    """Return an error for one `git ls-files --eol` row whose bytes break its attributes."""
    info, _, path = row.partition("\t")
    fields = info.split()
    if len(fields) < 3 or fields[1] not in CRLF_WORKTREE or "eol=crlf" in fields[2:]:
        return None
    return f"{path} has CRLF line endings in the working tree; .gitattributes checks it out as LF"


def check(root: Path) -> list[str]:
    try:
        rows = _eol_rows(root)
    except (OSError, subprocess.CalledProcessError) as error:
        return [f"line-ending gate could not list tracked files with git: {error}"]
    return [problem for row in rows if (problem := violation(row)) is not None]
