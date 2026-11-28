"""Release-bound check of the committed E-12/WDEV entropy characterization.

Every summary under ``entropy-characterization/results`` must come from the
pinned NIST SP 800-90B tool, and its datasets must re-derive byte for byte from
the committed capture. The camera's most conservative assessed min-entropy,
over one accepted health window, must cover a 256-bit seed on its own.
"""
from __future__ import annotations

import json
from pathlib import Path
import sys
from typing import Any

_FIRMWARE_CHECKS = Path(__file__).resolve().parents[2] / "firmware"
if str(_FIRMWARE_CHECKS) not in sys.path:
    sys.path.insert(0, str(_FIRMWARE_CHECKS))

from entropy import capture, datasets, nist  # noqa: E402

SCHEMA = "kaskold-entropy-assessment-1"
SOURCES = ("e12", "wdev")
SEED_BITS = 256
ASSESSED = "h_assessed_bits_per_sample"
VALIDATED = "h_validated_bits_per_sample"
# The bound takes the lowest estimate of every camera dataset, raw frames included.
CAMERA_BOUND_DATASETS = ("e12-delta", "e12-delta-replica", "e12-delta-columns", "e12-raw")
CAMERA_WINDOW_SAMPLES = (datasets.FRAMES_PER_WINDOW - 1) * datasets.FRAME_WIDTH * datasets.FRAME_HEIGHT


def _entropy(entry: object, key: str) -> float | None:
    """The positive min-entropy an assessment entry records, else ``None``."""
    value = entry.get(key) if isinstance(entry, dict) else None
    if isinstance(value, (int, float)) and not isinstance(value, bool) and value > 0:
        return float(value)
    return None


def _tool_errors(label: str, summary: dict[str, Any], pinned: str) -> list[str]:
    tool = summary.get("tool")
    if isinstance(tool, dict) and tool.get("image") == nist.IMAGE and tool.get("commit") == pinned:
        return []
    return [f"{label}: must be assessed by {nist.IMAGE} built from the pinned commit {pinned}"]


def _assessment_errors(label: str, summary: dict[str, Any]) -> list[str]:
    entries = summary.get("datasets")
    if not isinstance(entries, dict) or not entries:
        return [f"{label}: no assessed datasets"]
    return [
        f"{label}: {name} has no positive assessed min-entropy"
        for name, entry in entries.items()
        if _entropy(entry, ASSESSED) is None
    ]


def _recorded_digests(summary: dict[str, Any]) -> tuple[dict[str, object], object]:
    names = {name: entry.get("sha256") for name, entry in summary["datasets"].items()}
    restart = summary.get("restart")
    return names, restart.get("sha256") if isinstance(restart, dict) else None


def _derivation_errors(root: Path, label: str, summary: dict[str, Any]) -> list[str]:
    path = summary.get("capture")
    if not isinstance(path, str) or not (root / path / "manifest.json").is_file():
        return [f"{label}: capture {path!r} is not committed"]
    try:
        derived = capture.derived_digests(root / path)
    except (OSError, ValueError, KeyError, TypeError) as exc:
        return [f"{label}: capture {path} does not re-derive: {exc}"]
    if derived != _recorded_digests(summary):
        return [f"{label}: dataset digests do not match capture {path}"]
    return []


def camera_window_bits(summary: dict[str, Any]) -> float | None:
    """Conservative assessed min-entropy of one accepted camera window, in bits."""
    entries = summary["datasets"]
    values = [_entropy(entries.get(name), ASSESSED) for name in CAMERA_BOUND_DATASETS]
    values.append(_entropy(summary.get("restart"), VALIDATED))
    if any(value is None for value in values):
        return None
    return min(value for value in values if value is not None) * CAMERA_WINDOW_SAMPLES


def _camera_errors(label: str, summary: dict[str, Any]) -> list[str]:
    bits = camera_window_bits(summary)
    if bits is None:
        return [f"{label}: needs {', '.join(CAMERA_BOUND_DATASETS)} and a validated restart assessment"]
    if bits < SEED_BITS:
        return [f"{label}: one camera window assesses at {bits:.1f} bits, below the {SEED_BITS}-bit seed"]
    return []


def _summary_errors(root: Path, summary: dict[str, Any], label: str, pinned: str) -> list[str]:
    errors = _tool_errors(label, summary, pinned)
    assessment = _assessment_errors(label, summary)
    if assessment:
        return errors + assessment
    errors += _derivation_errors(root, label, summary)
    if summary["source"] == "e12":
        errors += _camera_errors(label, summary)
    return errors


def _load(path: Path, label: str) -> tuple[dict[str, Any] | None, list[str]]:
    try:
        summary = json.loads(path.read_text(encoding="utf-8"))
    except (OSError, ValueError) as exc:
        return None, [f"{label}: {exc}"]
    if not isinstance(summary, dict) or summary.get("schema") != SCHEMA:
        return None, [f"{label}: schema must be {SCHEMA}"]
    if summary.get("source") not in SOURCES:
        return None, [f"{label}: source must be one of {', '.join(SOURCES)}"]
    return summary, []


def verify(evidence: Path) -> list[str]:
    """Errors in the entropy evidence at ``evidence``; captures resolve from its parent."""
    try:
        pinned = nist.tool_commit(evidence / "nist" / "Dockerfile")
    except (OSError, RuntimeError) as exc:
        return [f"entropy characterization: {exc}"]
    errors: list[str] = []
    passing: set[str] = set()
    for path in sorted((evidence / "results").glob("*/summary.json")):
        label = path.relative_to(evidence.parent).as_posix()
        summary, summary_errors = _load(path, label)
        if summary is not None:
            summary_errors = _summary_errors(evidence.parent, summary, label, pinned)
            if not summary_errors:
                passing.add(summary["source"])
        errors += summary_errors
    errors += [
        f"entropy characterization: no passing {source} assessment under {evidence.name}/results"
        for source in SOURCES
        if source not in passing
    ]
    return errors
