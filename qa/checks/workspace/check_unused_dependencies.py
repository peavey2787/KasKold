#!/usr/bin/env python3
"""Fail when a host Cargo workspace declares a dependency its code never uses.

Cargo's `cargo::unused_dependencies` lint warns on newer stable toolchains, but
the pinned stable QA toolchain predates it. The pinned nightly reports it under
`-Zcargo-lints`, so each workspace with a committed lockfile is checked with
that toolchain, in the configuration its own tests build. The firmware
workspace builds only for Xtensa, which the pinned nightly cannot target, and
host checks cannot see a dependency used only by WebAssembly builds: those
belong under `[target.'cfg(target_arch = "wasm32")'.dependencies]`.
"""
from __future__ import annotations

import os
import re
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[3]
sys.path.insert(0, str(ROOT / "qa/checks"))

from toolchains import load_toolchains  # noqa: E402

FIRMWARE_WORKSPACE = "apps/kaskold-hardware"
# The simulator's board and trust-policy features exclude each other, so it is
# checked in its default build; every other workspace with all features on.
DEFAULT_FEATURE_WORKSPACES = frozenset({"qa/firmware-sim"})
TARGET_DIR = ROOT / "target/cargo-lints"
# Build settings a calling QA step may export that would change what is checked.
INHERITED_BUILD_SETTINGS = (
    "RUSTC", "RUSTDOC", "RUSTFLAGS", "CARGO_ENCODED_RUSTFLAGS", "CARGO_BUILD_TARGET",
)
UNUSED_DEPENDENCY = re.compile(
    r"^warning: unused dependency\b[^\n]*\n\s*--> (?P<site>\S+):\d+$", re.MULTILINE
)


def lint_workspaces() -> list[str]:
    """Every host workspace with a committed lockfile, relative to the root."""
    listed = subprocess.run(
        ["git", "ls-files", "*Cargo.lock"],
        cwd=ROOT, check=True, capture_output=True, text=True,
    ).stdout.split()
    workspaces = {Path(lockfile).parent.as_posix() for lockfile in listed}
    return sorted(workspaces - {FIRMWARE_WORKSPACE})


def feature_args(workspace: str) -> list[str]:
    return [] if workspace in DEFAULT_FEATURE_WORKSPACES else ["--all-features"]


def lint_environment() -> dict[str, str]:
    env = {
        name: value for name, value in os.environ.items()
        if name not in INHERITED_BUILD_SETTINGS
    }
    env["CARGO_TARGET_DIR"] = str(TARGET_DIR)
    # Colour codes would hide each warning from the report pattern, and the gate would pass.
    env["CARGO_TERM_COLOR"] = "never"
    return env


def unused_dependency_sites(output: str) -> list[str]:
    """The `manifest:line` of each dependency cargo reports as unused."""
    return [match.group("site") for match in UNUSED_DEPENDENCY.finditer(output)]


def check_workspace(workspace: str, toolchain: str, env: dict[str, str]) -> list[str]:
    command = [
        "rustup", "run", toolchain, "cargo", "check", "-Zcargo-lints",
        "--workspace", "--all-targets", "--locked", *feature_args(workspace),
    ]
    print(f"==> cargo check -Zcargo-lints {workspace}", flush=True)
    result = subprocess.run(
        command, cwd=ROOT / workspace, env=env, capture_output=True,
        text=True, encoding="utf-8", errors="replace",
    )
    output = result.stdout + result.stderr
    if result.returncode != 0:
        print(output, flush=True)
        return [f"{workspace}: cargo check failed with exit code {result.returncode}"]
    return [
        f"{workspace}: unused dependency at {site}"
        for site in unused_dependency_sites(output)
    ]


def main() -> int:
    toolchain = load_toolchains()["KASKOLD_BRANCH_RUST"]
    env = lint_environment()
    failures = [
        failure
        for workspace in lint_workspaces()
        for failure in check_workspace(workspace, toolchain, env)
    ]
    for failure in failures:
        print(f"FAIL: {failure}")
    if failures:
        print("Remove each unused dependency, or declare one that only WebAssembly "
              "builds use under [target.'cfg(target_arch = \"wasm32\")'.dependencies].")
        return 1
    print("PASS: every host Cargo workspace uses each dependency it declares")
    return 0


if __name__ == "__main__":
    sys.exit(main())
