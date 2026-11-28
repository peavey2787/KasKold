"""Derive NIST SP 800-90B datasets from verified capture records.

Camera samples are temporal deltas: ``(frame[t+1][i] - frame[t][i]) mod 256``
for consecutive frames of one production health window. The delta removes
the static scene, so what is measured is the sensor's temporal noise and
not picture content an observer could predict. Raw frame bytes are also
assessed for reference. The restart matrix (SP 800-90B Section 3.1.4) holds
the first 1 000 delta samples of each restart session's first frame pair.

Only frames from the health window that production accepted are assessed.
Production refuses to generate a seed when the camera health test fails, so
the health test is part of the entropy source and its rejected output is not.
The firmware streams only healthy sessions; each record is still checked
against its session's META health report.
"""

from __future__ import annotations

from collections.abc import Iterable, Iterator
from dataclasses import dataclass

from .kstream import Record

SAMPLES = 1_000_000
RESTART_ROWS = 1_000
RESTART_COLUMNS = 1_000
FRAMES_PER_WINDOW = 8
FRAME_WIDTH = 320
FRAME_HEIGHT = 240


class DatasetError(ValueError):
    """The capture cannot supply a dataset of the size SP 800-90B requires."""


@dataclass(frozen=True)
class Frame:
    session: int
    tag: int
    data: bytes


def healthy_sessions(meta: Iterable[dict[str, str]]) -> set[int]:
    """Sessions whose META line reports a healthy camera window."""
    return {
        int(entry["session"])
        for entry in meta
        if entry.get("source") == "e12" and "session" in entry and entry.get("healthy") == "true"
    }


def camera_frames(records: Iterable[Record], healthy: set[int]) -> list[Frame]:
    """Return the E-12 frames in capture order, all from healthy sessions."""
    frames = []
    for record in records:
        if record.label[0] != "e12" or len(record.label) != 3:
            raise DatasetError(f"not an E-12 camera record: {record.label}")
        frame = Frame(int(record.label[1]), int(record.label[2]), record.data)
        if frame.session not in healthy:
            raise DatasetError(f"session {frame.session} streamed frames without a healthy report")
        frames.append(frame)
    return frames


def delta(earlier: bytes, later: bytes) -> bytes:
    """Per-pixel temporal difference modulo 256."""
    if len(earlier) != len(later):
        raise DatasetError("frame pair lengths differ")
    return bytes((after - before) & 0xFF for before, after in zip(earlier, later))


def window_pairs(frames: list[Frame]) -> Iterator[tuple[Frame, Frame]]:
    """Yield consecutive frames that the production tracker compares."""
    for earlier, later in zip(frames, frames[1:]):
        same_window = earlier.tag // FRAMES_PER_WINDOW == later.tag // FRAMES_PER_WINDOW
        if earlier.session == later.session and same_window and later.tag == earlier.tag + 1:
            yield earlier, later


def full_frames(frames: list[Frame]) -> list[Frame]:
    return [frame for frame in frames if len(frame.data) == FRAME_WIDTH * FRAME_HEIGHT]


def transpose(frame: bytes) -> bytes:
    """Column-major order, so the estimators see vertical neighbours adjacently."""
    return bytes(frame[row * FRAME_WIDTH + column] for column in range(FRAME_WIDTH) for row in range(FRAME_HEIGHT))


def _take(stream: Iterable[bytes], count: int, skip: int, name: str) -> bytes:
    data = bytearray()
    for chunk in stream:
        data += chunk
        if len(data) >= skip + count:
            return bytes(data[skip : skip + count])
    raise DatasetError(f"{name}: capture holds {len(data)} samples, needs {skip + count}")


def camera_datasets(frames: list[Frame]) -> dict[str, bytes]:
    """The sequential camera datasets, each exactly ``SAMPLES`` 8-bit samples."""
    full = full_frames(frames)
    deltas = [delta(a.data, b.data) for a, b in window_pairs(full)]
    return {
        "e12-delta": _take(deltas, SAMPLES, 0, "e12-delta"),
        "e12-delta-replica": _take(deltas, SAMPLES, SAMPLES, "e12-delta-replica"),
        "e12-delta-columns": _take((transpose(d) for d in deltas), SAMPLES, 0, "e12-delta-columns"),
        "e12-raw": _take((frame.data for frame in full), SAMPLES, 0, "e12-raw"),
    }


def restart_matrix(frames: list[Frame]) -> bytes:
    """1 000 restart rows of 1 000 samples, row-major, as ``ea_restart`` reads."""
    rows = []
    restart = [frame for frame in frames if len(frame.data) == RESTART_COLUMNS]
    for earlier, later in window_pairs(restart):
        if earlier.tag % FRAMES_PER_WINDOW == 0:
            rows.append(delta(earlier.data, later.data))
    if len(rows) < RESTART_ROWS:
        raise DatasetError(f"restart: {len(rows)} usable sessions, needs {RESTART_ROWS}")
    return b"".join(rows[:RESTART_ROWS])


def wdev_datasets(records: Iterable[Record]) -> dict[str, bytes]:
    """One 8-bit dataset per WDEV sample spacing, named by that spacing."""
    datasets = {}
    for record in records:
        if record.label[0] != "wdev" or len(record.label) != 3:
            raise DatasetError(f"not a WDEV record: {record.label}")
        if len(record.data) < SAMPLES:
            raise DatasetError(f"wdev spacing {record.label[2]}: {len(record.data)} samples")
        datasets[f"wdev-spacing-{record.label[2]}"] = record.data[:SAMPLES]
    return datasets
