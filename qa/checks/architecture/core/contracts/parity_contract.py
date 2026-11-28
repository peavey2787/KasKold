"""The original 1.0.7 parity contract names code that exists and values that code holds.

`qa/contracts/parity/original_feature_capabilities.json` maps every feature and
numeric limit of the last pre-2.0 release to its current owners and paths. A
path is repository-relative, or `kaspa-portal/src/...` for code in the locked
Kaspa Portal dependency. Each numeric limit carries evidence: a pattern whose
captured integers are the current value, or a count of matching lines, read
from the files the contract names. Every original firmware feature flag either
still exists or is listed in an accepted removal.
"""

from __future__ import annotations

from collections.abc import Callable, Iterable
import json
from pathlib import Path
import re
import sys
import tomllib
from typing import Any

sys.path.insert(0, str(Path(__file__).resolve().parents[3]))
from portal_source import portal_root  # noqa: E402

CONTRACT = "qa/contracts/parity/original_feature_capabilities.json"
HARDWARE_MANIFEST = "apps/kaskold-hardware/Cargo.toml"
PACKAGE_GLOBS = ("apps/*/Cargo.toml", "crates/*/Cargo.toml")
PORTAL_PREFIX = "kaspa-portal/src/"
PORTAL_OWNER = "kaspa-portal"
SCHEMA_VERSION = 1

Resolver = Callable[[str], Path]


def resolver(root: Path, portal_src: Path) -> Resolver:
    """Map a contract path to the repository or the locked Portal `src/` tree."""

    def resolve(path: str) -> Path:
        if path.startswith(PORTAL_PREFIX):
            return portal_src / path[len(PORTAL_PREFIX):]
        return root / path

    return resolve


def _packages(root: Path) -> set[str]:
    names: set[str] = set()
    for pattern in PACKAGE_GLOBS:
        for manifest in root.glob(pattern):
            package = tomllib.loads(manifest.read_text(encoding="utf-8")).get("package", {})
            if "name" in package:
                names.add(package["name"])
    return names


def _id_errors(contract: dict[str, Any]) -> list[str]:
    ids = [
        entry["id"]
        for key in ("features", "numeric_capabilities", "known_parity_deltas")
        for entry in contract[key]
    ]
    duplicates = sorted({entry for entry in ids if ids.count(entry) > 1})
    return [f"parity contract: id {entry} is used more than once" for entry in duplicates]


def _status_errors(contract: dict[str, Any]) -> list[str]:
    errors = [
        f"parity contract: {feature['id']} has undeclared status {feature['current']['status']!r}"
        for feature in contract["features"]
        if feature["current"]["status"] not in contract["status_values"]
    ]
    errors += [
        f"parity contract: {numeric['id']} has undeclared status {numeric['status']!r}"
        for numeric in contract["numeric_capabilities"]
        if numeric["status"] not in contract["numeric_status_values"]
    ]
    return errors


def _path_errors(entry_id: str, paths: Iterable[str], resolve: Resolver) -> list[str]:
    return [
        f"parity contract: {entry_id} names {path}, which does not exist"
        for path in paths
        if not resolve(path).exists()
    ]


def _owner_errors(feature: dict[str, Any], root: Path, packages: set[str]) -> list[str]:
    current = feature["current"]
    errors = [
        f"parity contract: {feature['id']} owner {owner} is neither a workspace package nor a path"
        for owner in current["owners"]
        if owner != PORTAL_OWNER and owner not in packages and not (root / owner).exists()
    ]
    in_portal = any(path.startswith(PORTAL_PREFIX) for path in current["paths"])
    if in_portal != (PORTAL_OWNER in current["owners"]):
        errors.append(
            f"parity contract: {feature['id']} must list {PORTAL_OWNER} as an owner exactly when a path is in Kaspa Portal"
        )
    return errors


def _feature_errors(contract: dict[str, Any], root: Path, resolve: Resolver) -> list[str]:
    packages = _packages(root)
    errors: list[str] = []
    for feature in contract["features"]:
        errors += _owner_errors(feature, root, packages)
        errors += _path_errors(feature["id"], feature["current"]["paths"], resolve)
    return errors


def _files(path: Path) -> list[Path]:
    return sorted(path.rglob("*.rs")) if path.is_dir() else [path]


def _observed(evidence: dict[str, str], resolve: Resolver) -> list[int]:
    """Integers the evidence reads: every captured group, or the match count."""
    text = "\n".join(file.read_text(encoding="utf-8", errors="replace") for file in _files(resolve(evidence["path"])))
    if "count" in evidence:
        return [len(re.findall(evidence["count"], text))]
    return [int(group.replace("_", ""), 0) for match in re.finditer(evidence["pattern"], text) for group in match.groups()]


def _claimed(numeric: dict[str, Any]) -> list[int]:
    value: Any = numeric["current"] if "current" in numeric else numeric["current_minimum"]
    if isinstance(value, dict):
        return list(value.values())
    return list(value) if isinstance(value, list) else [value]


def _within(path: str, roots: Iterable[str]) -> bool:
    return any(path == root or path.startswith(root.rstrip("/") + "/") for root in roots)


def _evidence_values(numeric: dict[str, Any], resolve: Resolver) -> tuple[list[int], list[str]]:
    values: list[int] = []
    errors: list[str] = []
    for evidence in numeric.get("current_evidence", []):
        if not _within(evidence["path"], numeric["current_paths"]):
            errors.append(f"parity contract: {numeric['id']} evidence {evidence['path']} is outside its current_paths")
        elif not resolve(evidence["path"]).exists():
            errors.append(f"parity contract: {numeric['id']} evidence {evidence['path']} does not exist")
        else:
            found = _observed(evidence, resolve)
            values += found
            if not found:
                errors.append(f"parity contract: {numeric['id']} evidence matches nothing in {evidence['path']}")
    return values, errors


def _value_errors(numeric: dict[str, Any], observed: list[int]) -> list[str]:
    claimed = _claimed(numeric)
    if "current_minimum" in numeric:
        total = sum(observed)
        if total < claimed[0]:
            return [f"parity contract: {numeric['id']} claims at least {claimed[0]}, the code holds {total}"]
        return []
    if sorted(set(observed)) != sorted(set(claimed)):
        return [f"parity contract: {numeric['id']} claims {sorted(set(claimed))}, the code holds {sorted(set(observed))}"]
    return []


def _numeric_errors(contract: dict[str, Any], resolve: Resolver) -> list[str]:
    errors: list[str] = []
    for numeric in contract["numeric_capabilities"]:
        errors += _path_errors(numeric["id"], numeric["current_paths"], resolve)
        if not numeric.get("current_evidence"):
            errors.append(f"parity contract: {numeric['id']} has no current_evidence")
            continue
        observed, evidence_errors = _evidence_values(numeric, resolve)
        errors += evidence_errors or _value_errors(numeric, observed)
    return errors


def _removed_flags(contract: dict[str, Any]) -> set[str]:
    return {
        flag
        for delta in contract["known_parity_deltas"]
        if delta["disposition"] == "accepted_removal"
        for flag in delta.get("firmware_feature_flags", [])
    }


def _flag_errors(contract: dict[str, Any], hardware: dict[str, Any]) -> list[str]:
    features = set(hardware.get("features", {}))
    removed = _removed_flags(contract)
    errors = [
        f"parity contract: original firmware flag {flag} is neither a hardware feature nor an accepted removal"
        for flag in contract["original_firmware_feature_flags"]
        if flag not in features and flag not in removed
    ]
    errors += [
        f"parity contract: firmware flag {flag} is listed as removed but still exists"
        for flag in sorted(removed & features)
    ]
    return errors


def _delta_errors(contract: dict[str, Any]) -> list[str]:
    active = {feature["id"] for feature in contract["features"]}
    return [
        f"parity contract: {delta['id']} removes {feature}, which is still listed as a feature"
        for delta in contract["known_parity_deltas"]
        if delta["disposition"] == "accepted_removal"
        for feature in delta.get("features", [])
        if feature in active
    ]


def _version_errors(contract: dict[str, Any], hardware: dict[str, Any]) -> list[str]:
    expected = contract["refactored_target"]["package_version"]
    actual = hardware["package"]["version"]
    if expected == actual:
        return []
    return [f"parity contract: refactored_target {expected} does not match {HARDWARE_MANIFEST} version {actual}"]


def verify(contract: dict[str, Any], root: Path, portal_src: Path) -> list[str]:
    """Every error in `contract` against the repository at `root`."""
    if contract.get("schema_version") != SCHEMA_VERSION:
        return [f"parity contract: schema_version must be {SCHEMA_VERSION}"]
    resolve = resolver(root, portal_src)
    hardware = tomllib.loads((root / HARDWARE_MANIFEST).read_text(encoding="utf-8"))
    return [
        *_id_errors(contract),
        *_status_errors(contract),
        *_feature_errors(contract, root, resolve),
        *_numeric_errors(contract, resolve),
        *_flag_errors(contract, hardware),
        *_delta_errors(contract),
        *_version_errors(contract, hardware),
    ]


def check(root: Path) -> list[str]:
    contract = json.loads((root / CONTRACT).read_text(encoding="utf-8"))
    return verify(contract, root, portal_root())
