"""Build a small, valid entropy-characterization tree for release-gate tests.

The captures hold just enough seeded pseudo-random frames for every SP 800-90B
dataset, and each summary records the digests those captures re-derive to.
"""
from __future__ import annotations

import gzip
import json
from pathlib import Path
import random
import shutil
import sys

ROOT = Path(__file__).resolve().parents[4]
for directory in ("qa/checks/firmware", "qa/checks/release"):
    if str(ROOT / directory) not in sys.path:
        sys.path.insert(0, str(ROOT / directory))

from entropy import capture, datasets, nist  # noqa: E402
from readiness import entropy_characterization as gate  # noqa: E402

FULL_SESSIONS = 4
FRAME_BYTES = datasets.FRAME_WIDTH * datasets.FRAME_HEIGHT
ENTROPY = 0.5
Label = tuple[str, str, str]


def _e12_records(rng: random.Random) -> list[tuple[Label, bytes]]:
    records = []
    for session in range(FULL_SESSIONS):
        for tag in range(datasets.FRAMES_PER_WINDOW):
            records.append((("e12", str(session), str(tag)), rng.randbytes(FRAME_BYTES)))
    for session in range(FULL_SESSIONS, FULL_SESSIONS + datasets.RESTART_ROWS):
        for tag in (0, 1):
            records.append((("e12", str(session), str(tag)), rng.randbytes(datasets.RESTART_COLUMNS)))
    return records


def _meta(source: str, records: list[tuple[Label, bytes]]) -> list[dict[str, str]]:
    sessions = sorted({int(label[1]) for label, _ in records})
    return [{"source": source, "session": str(session), "healthy": "true"} for session in sessions]


def _write_capture(directory: Path, source: str, records: list[tuple[Label, bytes]]) -> None:
    directory.mkdir(parents=True)
    index, offset = [], 0
    with gzip.GzipFile(directory / "records.bin.gz", "wb", mtime=0, compresslevel=1) as packed:
        for label, data in records:
            packed.write(data)
            index.append({"label": list(label), "offset": offset, "bytes": len(data)})
            offset += len(data)
    manifest = {"source": source, "condition": "fixture", "meta": _meta(source, records), "records": index}
    (directory / "manifest.json").write_text(json.dumps(manifest), encoding="utf-8")


def dockerfile(root: Path) -> Path:
    return root / "entropy-characterization" / "nist" / "Dockerfile"


def summary_path(root: Path, source: str) -> Path:
    return root / "entropy-characterization" / "results" / f"{source}-fixture" / "summary.json"


def write_summary(root: Path, source: str, summary: dict[str, object]) -> None:
    summary_path(root, source).write_text(json.dumps(summary), encoding="utf-8")


def _summary(root: Path, source: str, capture_dir: Path) -> dict[str, object]:
    names, restart = capture.derived_digests(capture_dir)
    summary: dict[str, object] = {
        "schema": gate.SCHEMA,
        "capture": capture_dir.relative_to(root).as_posix(),
        "source": source,
        "condition": "fixture",
        "tool": {"image": nist.IMAGE, "commit": nist.tool_commit(dockerfile(root))},
        "datasets": {name: {"sha256": digest, gate.ASSESSED: ENTROPY} for name, digest in names.items()},
    }
    if restart is not None:
        summary["restart"] = {"sha256": restart, gate.VALIDATED: ENTROPY}
    return summary


def build(root: Path) -> Path:
    """A passing evidence tree under ``root``; returns its evidence directory."""
    evidence = root / "entropy-characterization"
    dockerfile(root).parent.mkdir(parents=True)
    shutil.copyfile(dockerfile(ROOT), dockerfile(root))
    rng = random.Random(90)
    sources = {
        "e12": _e12_records(rng),
        "wdev": [(("wdev", "0", "40"), rng.randbytes(datasets.SAMPLES))],
    }
    for source, records in sources.items():
        capture_dir = evidence / "data" / f"{source}-fixture"
        _write_capture(capture_dir, source, records)
        summary_path(root, source).parent.mkdir(parents=True)
        write_summary(root, source, _summary(root, source, capture_dir))
    return evidence
