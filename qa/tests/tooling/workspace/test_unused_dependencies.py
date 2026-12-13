#!/usr/bin/env python3
"""Regression tests for the unused-dependency gate."""
from __future__ import annotations

import contextlib
import importlib.util
import io
import subprocess
import sys
import unittest
from pathlib import Path
from types import ModuleType
from unittest import mock

ROOT = Path(__file__).resolve().parents[4]
FIRMWARE_WORKSPACE = "apps/kaskold-hardware"

NIGHTLY_REPORT = """\
    Checking online-watcher v2.0.0 (crates/online-watcher)
warning: unused dependency
  --> crates\\online-watcher\\Cargo.toml:27:1
   |
27 | js-sys = "=0.3.97"
   | ^^^^^^^^^^^^^^^^^^
   |
   = note: `cargo::unused_dependencies` is set to `warn` by default
help: consider removing the unused dependency
warning: `online-watcher` (manifest) generated 1 warning
"""
STABLE_REPORT = """\
warning: unused dependency `kaskold-protocol`
  --> crates/offline-signer/Cargo.toml:16:1
   |
   = note: `cargo::unused_dependencies` is set to `warn` by default
help: consider removing the dependency on `kaskold-protocol`
"""
OTHER_WARNINGS = """\
warning: binaries should have a kebab-case name
  --> Cargo.toml:39:8
warning: unused variable: `count`
  --> src/lib.rs:3:9
"""


def load(name: str, relative: str) -> ModuleType:
    spec = importlib.util.spec_from_file_location(name, ROOT / relative)
    assert spec and spec.loader
    module = importlib.util.module_from_spec(spec)
    sys.modules[name] = module
    spec.loader.exec_module(module)
    return module


gate = load("unused_dependencies_under_test", "qa/checks/workspace/check_unused_dependencies.py")


def cargo_result(returncode: int, stderr: str) -> subprocess.CompletedProcess[str]:
    return subprocess.CompletedProcess(args=[], returncode=returncode, stdout="", stderr=stderr)


def run_gate(results: dict[str, subprocess.CompletedProcess[str]]) -> tuple[int, str, list]:
    """Run the gate over the given workspaces with cargo replaced by `results`."""
    def fake_cargo(command: list[str], **kwargs: object) -> subprocess.CompletedProcess[str]:
        workspace = Path(str(kwargs["cwd"])).relative_to(ROOT).as_posix()
        return results[workspace]

    output = io.StringIO()
    with mock.patch.object(gate, "lint_workspaces", return_value=list(results)), \
            mock.patch.object(gate, "load_toolchains", return_value={"KASKOLD_BRANCH_RUST": "nightly-pinned"}), \
            mock.patch.object(gate.subprocess, "run", side_effect=fake_cargo) as cargo, \
            contextlib.redirect_stdout(output):
        returncode = gate.main()
    return returncode, output.getvalue(), cargo.call_args_list


class UnusedDependencySites(unittest.TestCase):
    def test_reads_the_manifest_line_from_nightly_and_stable_reports(self) -> None:
        self.assertEqual(
            gate.unused_dependency_sites(NIGHTLY_REPORT + STABLE_REPORT),
            ["crates\\online-watcher\\Cargo.toml:27", "crates/offline-signer/Cargo.toml:16"],
        )

    def test_other_warnings_are_not_unused_dependencies(self) -> None:
        self.assertEqual(gate.unused_dependency_sites(OTHER_WARNINGS), [])


class Workspaces(unittest.TestCase):
    def test_checks_every_lock_workspace_except_the_xtensa_firmware(self) -> None:
        lockfiles = load("lockfile_policy_for_unused_dependencies", "qa/checks/workspace/check_lockfile.py")
        locked = {lock.parent.relative_to(ROOT).as_posix() for lock in lockfiles.WORKSPACES}
        self.assertIn(FIRMWARE_WORKSPACE, locked)
        self.assertEqual(set(gate.lint_workspaces()), locked - {FIRMWARE_WORKSPACE})

    def test_only_the_simulator_builds_with_its_default_features(self) -> None:
        self.assertEqual(gate.feature_args("qa/firmware-sim"), [])
        for workspace in (".", "apps/kaskold-companion-web", "qa/fuzz"):
            self.assertEqual(gate.feature_args(workspace), ["--all-features"])

    def test_inherited_build_and_colour_settings_do_not_reach_cargo(self) -> None:
        inherited = {
            "CARGO_TERM_COLOR": "always",
            "RUSTFLAGS": "-Cinstrument-coverage",
            "CARGO_ENCODED_RUSTFLAGS": "-Cinstrument-coverage",
            "CARGO_BUILD_TARGET": "wasm32-unknown-unknown",
            "RUSTC": "sccache",
            "RUSTDOC": "rustdoc-wrapper",
            "PATH": "/usr/bin",
        }
        with mock.patch.dict(gate.os.environ, inherited, clear=True):
            env = gate.lint_environment()
        self.assertEqual(env, {
            "PATH": "/usr/bin",
            "CARGO_TARGET_DIR": str(ROOT / "target/cargo-lints"),
            "CARGO_TERM_COLOR": "never",
        })


class Gate(unittest.TestCase):
    def test_an_unused_dependency_fails_and_names_its_manifest_line(self) -> None:
        returncode, output, _ = run_gate({
            ".": cargo_result(0, STABLE_REPORT),
            "qa": cargo_result(0, OTHER_WARNINGS),
        })
        self.assertEqual(returncode, 1)
        self.assertIn("FAIL: .: unused dependency at crates/offline-signer/Cargo.toml:16", output)
        self.assertNotIn("FAIL: qa", output)
        self.assertNotIn("PASS", output)

    def test_a_cargo_check_that_fails_to_build_fails_the_gate(self) -> None:
        returncode, output, _ = run_gate({"qa/fuzz": cargo_result(101, "error[E0433]: unresolved import\n")})
        self.assertEqual(returncode, 1)
        self.assertIn("error[E0433]: unresolved import", output)
        self.assertIn("FAIL: qa/fuzz: cargo check failed with exit code 101", output)

    def test_workspaces_without_unused_dependencies_pass(self) -> None:
        returncode, output, calls = run_gate({
            ".": cargo_result(0, OTHER_WARNINGS),
            "qa/firmware-sim": cargo_result(0, ""),
        })
        self.assertEqual(returncode, 0)
        self.assertIn("PASS: every host Cargo workspace uses each dependency it declares", output)
        root_command, simulator_command = (call.args[0] for call in calls)
        self.assertEqual(root_command, [
            "rustup", "run", "nightly-pinned", "cargo", "check", "-Zcargo-lints",
            "--workspace", "--all-targets", "--locked", "--all-features",
        ])
        self.assertEqual(simulator_command[-1], "--locked")
        self.assertEqual(calls[0].kwargs["env"]["CARGO_TARGET_DIR"], str(ROOT / "target/cargo-lints"))


if __name__ == "__main__":
    unittest.main()
