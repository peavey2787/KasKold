#!/usr/bin/env python3
"""Assess verified entropy captures with the pinned NIST SP 800-90B tool (E-12).

Each capture directory under ``entropy-characterization/data`` is turned into
its SP 800-90B datasets (``entropy.datasets``), assessed in a network-isolated
container, and summarised under ``entropy-characterization/results``. The
derived datasets are reproducible from the capture, so only their SHA-256
digests are kept.
"""

from __future__ import annotations

import argparse
from concurrent.futures import ThreadPoolExecutor
import json
from pathlib import Path
import sys

CHECKS_DIR = Path(__file__).resolve().parent
if str(CHECKS_DIR) not in sys.path:
    sys.path.insert(0, str(CHECKS_DIR))

from hil_evidence import ROOT  # noqa: E402
from entropy import capture as capture_data, datasets, nist  # noqa: E402

EVIDENCE = ROOT / "entropy-characterization"
DOCKERFILE = EVIDENCE / "nist" / "Dockerfile"
WORK_ROOT = ROOT / "target" / "qa" / "entropy"
PARALLEL_ASSESSMENTS = 4


def _write(work: Path, name: str, data: bytes) -> str:
    (work / f"{name}.bin").write_bytes(data)
    return capture_data.digest(data)


def _keep(results: Path, assessment: nist.Assessment) -> None:
    (results / f"{assessment.name}.json").write_text(json.dumps(assessment.report, indent=1) + "\n", encoding="utf-8")
    (results / f"{assessment.name}.txt").write_text(assessment.log, encoding="utf-8")


def assess(capture: Path) -> dict[str, object]:
    manifest, records = capture_data.load_records(capture)
    source = str(manifest["source"])
    sequential, restart_rows = capture_data.derive(manifest, records)
    work = WORK_ROOT / capture.name
    work.mkdir(parents=True, exist_ok=True)
    results = EVIDENCE / "results" / capture.name
    results.mkdir(parents=True, exist_ok=True)
    digests = {name: _write(work, name, data) for name, data in sequential.items()}
    with ThreadPoolExecutor(PARALLEL_ASSESSMENTS) as pool:
        assessments = list(pool.map(lambda name: nist.non_iid(work, name), sequential))
    summary: dict[str, object] = {
        "schema": "kaskold-entropy-assessment-1",
        "capture": capture.relative_to(ROOT).as_posix(),
        "source": source,
        "condition": manifest["condition"],
        "tool": {"image": nist.IMAGE, "commit": nist.tool_commit(DOCKERFILE)},
        "datasets": {},
    }
    entries: dict[str, object] = {}
    for assessment in assessments:
        _keep(results, assessment)
        entries[assessment.name] = {
            "sha256": digests[assessment.name],
            "samples": datasets.SAMPLES,
            "h_assessed_bits_per_sample": nist.assessed_entropy(assessment),
        }
    summary["datasets"] = entries
    if restart_rows is not None:
        summary["restart"] = _assess_restart(work, results, restart_rows, entries)
    (results / "summary.json").write_text(json.dumps(summary, indent=1) + "\n", encoding="utf-8")
    return summary


def _assess_restart(work: Path, results: Path, rows: bytes, entries: dict[str, object]) -> dict[str, object]:
    delta = entries["e12-delta"]
    assert isinstance(delta, dict)
    initial = float(delta["h_assessed_bits_per_sample"])
    digest = _write(work, "e12-restart", rows)
    assessment = nist.restart(work, "e12-restart", initial)
    _keep(results, assessment)
    return {
        "sha256": digest,
        "rows": datasets.RESTART_ROWS,
        "columns": datasets.RESTART_COLUMNS,
        "h_initial": initial,
        "h_validated_bits_per_sample": nist.validated_entropy(assessment),
    }


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("captures", nargs="+", type=Path, help="Capture directories to assess")
    args = parser.parse_args()
    nist.build_image(DOCKERFILE)
    for capture in args.captures:
        summary = assess(capture.resolve())
        print(json.dumps(summary, indent=1), flush=True)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
