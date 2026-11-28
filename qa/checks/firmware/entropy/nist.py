"""Run the pinned NIST SP 800-90B reference tool in a network-isolated container."""

from __future__ import annotations

from dataclasses import dataclass
import json
from pathlib import Path
import subprocess

IMAGE = "kaskold-nist-90b:v1.1.8"
COMMIT_ARG = "ARG NIST_COMMIT="
TOOL_DIR = "/opt/ea/cpp"
BITS_PER_SAMPLE = "8"


@dataclass(frozen=True)
class Assessment:
    name: str
    command: str
    log: str
    report: dict[str, object]


def tool_commit(dockerfile: Path) -> str:
    """The NIST source commit the checked-in Dockerfile pins."""
    for line in dockerfile.read_text(encoding="utf-8").splitlines():
        if line.startswith(COMMIT_ARG):
            return line[len(COMMIT_ARG):].strip()
    raise RuntimeError(f"{dockerfile}: no {COMMIT_ARG} pin")


def build_image(dockerfile: Path) -> None:
    """Build the tool image from the checked-in, commit-pinned Dockerfile."""
    subprocess.run(["docker", "build", "-t", IMAGE, str(dockerfile.parent)], check=True)


def _run(work: Path, name: str, arguments: list[str]) -> Assessment:
    command = [
        "docker", "run", "--rm", "--network", "none",
        "-v", f"{work.resolve()}:/data", "-w", "/data", IMAGE, *arguments,
    ]
    result = subprocess.run(command, capture_output=True, text=True, check=False)
    if result.returncode != 0:
        raise RuntimeError(f"{name}: NIST tool exited {result.returncode}\n{result.stdout}{result.stderr}")
    report = json.loads((work / f"{name}.json").read_text(encoding="utf-8"))
    return Assessment(name, " ".join(arguments), result.stdout, report)


def non_iid(work: Path, name: str) -> Assessment:
    """Initial entropy estimate H_I (Section 3.1.3) of ``<name>.bin``."""
    tool = f"{TOOL_DIR}/ea_non_iid"
    return _run(work, name, [tool, "-i", "-a", "-v", "-o", f"{name}.json", f"{name}.bin", BITS_PER_SAMPLE])


def restart(work: Path, name: str, initial_entropy: float) -> Assessment:
    """Restart sanity check and validation (Section 3.1.4) against ``initial_entropy``."""
    tool = f"{TOOL_DIR}/ea_restart"
    arguments = [tool, "-n", "-v", "-o", f"{name}.json", f"{name}.bin", BITS_PER_SAMPLE, f"{initial_entropy:.6f}"]
    return _run(work, name, arguments)


RESTART_PASSED = "Validation Test Passed"


def _overall(assessment: Assessment) -> dict[str, object]:
    """The report's ``Overall`` test case, from a run the tool finished without error."""
    cases = assessment.report.get("testCases")
    if assessment.report.get("errorLevel") != 0 or not isinstance(cases, list):
        raise RuntimeError(f"{assessment.name}: the tool did not finish cleanly")
    for case in cases:
        if isinstance(case, dict) and case.get("testCaseDesc") == "Overall":
            return case
    raise RuntimeError(f"{assessment.name}: report has no Overall result")


def _bits(assessment: Assessment, case: dict[str, object], key: str) -> float:
    value = case.get(key)
    if not isinstance(value, (int, float)):
        raise RuntimeError(f"{assessment.name}: Overall result has no {key}")
    return float(value)


def assessed_entropy(assessment: Assessment) -> float:
    """The tool's final per-sample min-entropy from a non-IID assessment."""
    return _bits(assessment, _overall(assessment), "hAssessed")


def validated_entropy(assessment: Assessment) -> float:
    """min(H_r, H_c, H_I) of a restart assessment that passed validation."""
    if RESTART_PASSED not in assessment.log:
        raise RuntimeError(f"{assessment.name}: restart validation did not pass")
    case = _overall(assessment)
    return min(_bits(assessment, case, key) for key in ("h_r", "h_c", "h_i"))
