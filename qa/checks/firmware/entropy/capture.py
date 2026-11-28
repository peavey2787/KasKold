"""Load a committed E-12/WDEV capture and derive its SP 800-90B datasets."""

from __future__ import annotations

import gzip
import hashlib
import json
from pathlib import Path

from . import datasets
from .kstream import Record

Datasets = tuple[dict[str, bytes], bytes | None]


def load_records(capture: Path) -> tuple[dict[str, object], list[Record]]:
    manifest = json.loads((capture / "manifest.json").read_text(encoding="utf-8"))
    with gzip.open(capture / "records.bin.gz", "rb") as packed:
        blob = packed.read()
    records = [
        Record(tuple(entry["label"]), blob[entry["offset"] : entry["offset"] + entry["bytes"]])
        for entry in manifest["records"]
    ]
    return manifest, records


def derive(manifest: dict[str, object], records: list[Record]) -> Datasets:
    """Sequential datasets plus, for the camera, the restart matrix."""
    if manifest["source"] == "e12":
        meta = manifest["meta"]
        if not isinstance(meta, list):
            raise datasets.DatasetError("capture manifest has no META list")
        frames = datasets.camera_frames(records, datasets.healthy_sessions(meta))
        return datasets.camera_datasets(frames), datasets.restart_matrix(frames)
    return datasets.wdev_datasets(records), None


def digest(data: bytes) -> str:
    return hashlib.sha256(data).hexdigest()


def derived_digests(capture: Path) -> tuple[dict[str, str], str | None]:
    """SHA-256 of every dataset the capture yields, and of its restart matrix."""
    sequential, restart = derive(*load_records(capture))
    names = {name: digest(data) for name, data in sequential.items()}
    return names, None if restart is None else digest(restart)
