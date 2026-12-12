#!/usr/bin/env python3
"""Regression tests for Cargo lockfile graph validation."""

from __future__ import annotations

from pathlib import Path
import re
import subprocess
import sys
import tomllib
import unittest

ROOT = Path(__file__).resolve().parents[4]
sys.path.insert(0, str(ROOT / "qa/checks"))

from workspace.check_lockfile import (  # noqa: E402
    WORKSPACES,
    validate_compatible_duplicates,
    validate_dependency_edges,
    validate_feature_scope,
    validate_reachability,
    validate_lock,
    validate_manifest_lock_alignment,
    validate_portal_commit_alignment,
)


REGISTRY = "registry+https://github.com/rust-lang/crates.io-index"


class LockfilePolicyTests(unittest.TestCase):
    def test_rejects_parallel_cargo_compatible_versions(self) -> None:
        packages = [
            {
                "name": "generic-array",
                "version": "0.14.7",
                "source": REGISTRY,
            },
            {
                "name": "generic-array",
                "version": "0.14.9",
                "source": REGISTRY,
            },
        ]
        errors = validate_compatible_duplicates("fixture", packages)
        self.assertEqual(len(errors), 1)
        self.assertIn("Cargo-compatible versions", errors[0])

    def test_allows_semver_incompatible_parallel_versions(self) -> None:
        packages = [
            {
                "name": "generic-array",
                "version": "0.14.7",
                "source": REGISTRY,
            },
            {
                "name": "generic-array",
                "version": "0.15.0",
                "source": REGISTRY,
            },
        ]
        self.assertEqual(validate_compatible_duplicates("fixture", packages), [])

    def test_rejects_ambiguous_unversioned_edge(self) -> None:
        packages = [
            {
                "name": "root",
                "version": "1.0.0",
                "dependencies": ["generic-array"],
            },
            {
                "name": "generic-array",
                "version": "0.14.7",
                "source": REGISTRY,
            },
            {
                "name": "generic-array",
                "version": "0.14.9",
                "source": REGISTRY,
            },
        ]
        errors = validate_dependency_edges("fixture", packages)
        self.assertEqual(len(errors), 1)
        self.assertIn("resolves to", errors[0])


    def test_rejects_unreachable_registry_package_records(self) -> None:
        packages = [
            {"name": "root", "version": "1.0.0", "dependencies": []},
            {"name": "orphan", "version": "1.2.3", "source": REGISTRY},
        ]
        errors = validate_reachability("fixture", packages)
        self.assertEqual(len(errors), 1)
        self.assertIn("orphan 1.2.3", errors[0])

    def test_accepts_fully_reachable_lock_graph(self) -> None:
        packages = [
            {"name": "root", "version": "1.0.0", "dependencies": ["dep"]},
            {"name": "dep", "version": "1.2.3", "source": REGISTRY},
        ]
        self.assertEqual(validate_reachability("fixture", packages), [])

    def test_rejects_tools_feature_scope_drift(self) -> None:
        import tomllib

        lock = tomllib.loads((ROOT / "tools/Cargo.lock").read_text())
        packages = [dict(package) for package in lock["package"]]
        k256 = next(package for package in packages if package["name"] == "k256")
        k256["dependencies"] = [*k256["dependencies"], "once_cell"]
        errors = validate_feature_scope(ROOT / "tools/Cargo.lock", packages)
        self.assertTrue(any("feature-scope drift for k256 0.14.0" in error for error in errors))

    def test_rejects_qa_sdk_target_dependency_drift(self) -> None:
        import tomllib

        lock = tomllib.loads((ROOT / "qa/Cargo.lock").read_text())
        packages = [dict(package) for package in lock["package"]]
        sdk = next(package for package in packages if package["name"] == "kaskold-sdk")
        sdk["dependencies"] = [
            dependency for dependency in sdk["dependencies"] if not dependency.startswith("js-sys")
        ]
        errors = validate_feature_scope(ROOT / "qa/Cargo.lock", packages)
        self.assertTrue(any("feature-scope drift for kaskold-sdk 2.0.0" in error for error in errors))

    def test_companion_lock_policy_allows_cargo_resolved_dev_edge_shape(self) -> None:
        import tomllib

        lock = tomllib.loads((ROOT / "apps/kaskold-companion-web/Cargo.lock").read_text())
        online = next(
            package
            for package in lock["package"]
            if package["name"] == "online-watcher" and "source" not in package
        )
        dependency_names = {value.split()[0] for value in online.get("dependencies", [])}
        self.assertIn("shared-signer", dependency_names)
        self.assertTrue(dependency_names <= {
            "blake2b_simd", "blake3", "getrandom",
            "hex", "hmac", "js-sys", "k256", "kaskold-protocol", "kaspa-portal", "offline-signer",
            "qrcode",
            "serde", "serde_json", "sha2", "shared-signer", "wasm-bindgen",
            "wasm-bindgen-futures", "web-sys",
        })

    def test_companion_qrcode_does_not_enable_unused_image_stack(self) -> None:
        import tomllib

        manifest = tomllib.loads((ROOT / "crates/online-watcher/Cargo.toml").read_text())
        qrcode = manifest["dependencies"]["qrcode"]
        self.assertEqual(qrcode["version"], "0.14.1")
        self.assertFalse(qrcode["default-features"])

        for relative in ("Cargo.lock", "apps/kaskold-companion-web/Cargo.lock", "apps/kaskold-vault-web/Cargo.lock"):
            lock = tomllib.loads((ROOT / relative).read_text())
            packages = lock["package"]
            qrcode_package = next(package for package in packages if package["name"] == "qrcode")
            self.assertNotIn("image", {value.split()[0] for value in qrcode_package.get("dependencies", [])})
            self.assertNotIn("image", {package["name"] for package in packages})


    def test_companion_and_vault_lockfiles_preserve_custody_split(self) -> None:
        import tomllib

        companion = tomllib.loads((ROOT / "apps/kaskold-companion-web/Cargo.lock").read_text())
        vault = tomllib.loads((ROOT / "apps/kaskold-vault-web/Cargo.lock").read_text())
        companion_local = {p["name"] for p in companion["package"] if "source" not in p}
        vault_local = {p["name"] for p in vault["package"] if "source" not in p}
        self.assertFalse({"hot-wallet", "vault-runtime", "offline-signer"} & companion_local)
        self.assertTrue({"hot-wallet", "vault-runtime", "offline-signer"} <= vault_local)
        self.assertNotIn("online-watcher", vault_local)

    def test_qa_lock_tracks_sdk_exact_wasm_target_pins(self) -> None:
        import tomllib

        manifest = tomllib.loads((ROOT / "crates/kaskold-sdk/Cargo.toml").read_text())
        target = manifest["target"]['cfg(target_arch = "wasm32")']["dependencies"]
        expected = {
            name: spec["version"].removeprefix("=")
            for name, spec in target.items()
            if isinstance(spec, dict) and str(spec.get("version", "")).startswith("=")
        }
        lock = tomllib.loads((ROOT / "qa/Cargo.lock").read_text())
        packages = lock["package"]
        actual = {
            name: next(package["version"] for package in packages if package["name"] == name)
            for name in expected
        }
        self.assertEqual(actual, expected)

    def test_repository_lockfiles_have_unambiguous_dependency_edges(self) -> None:
        errors: list[str] = []
        for lock, policy in WORKSPACES.items():
            errors.extend(validate_lock(lock, policy))
        self.assertEqual(errors, [])

    def test_repository_lockfiles_match_authored_manifests(self) -> None:
        self.assertEqual(validate_manifest_lock_alignment(), [])

    def test_rejects_a_workspace_left_on_another_portal_commit(self) -> None:
        portal = "git+https://example.invalid/kaspa-portal.git#"
        locks = {
            ROOT / name: {"package": [{"name": "kaspa-portal", "version": "0.1.0", "source": portal + commit}]}
            for name, commit in (("Cargo.lock", "aaaa"), ("apps/kaskold-hardware/Cargo.lock", "aaaa"))
        }
        locks[ROOT / "external/rqrr-nostd/Cargo.lock"] = {"package": [{"name": "rqrr", "version": "0.1.0"}]}
        self.assertEqual(validate_portal_commit_alignment(locks), [])
        locks[ROOT / "apps/kaskold-hardware/Cargo.lock"]["package"][0]["source"] = portal + "bbbb"
        errors = validate_portal_commit_alignment(locks)
        self.assertEqual(len(errors), 1)
        self.assertIn("apps/kaskold-hardware/Cargo.lock", errors[0].replace("\\", "/"))
        self.assertIn(portal + "bbbb", errors[0])

    def test_every_cargo_workspace_commits_a_checked_lockfile(self) -> None:
        # A workspace without a committed lock (the fuzz harness once was one)
        # resolves whatever the registry serves on the day CI runs it.
        tracked = subprocess.run(
            ["git", "ls-files", "*Cargo.toml"], cwd=ROOT, capture_output=True, text=True, check=True
        ).stdout.split()
        workspaces = {
            (ROOT / manifest).parent
            for manifest in tracked
            if "workspace" in tomllib.loads((ROOT / manifest).read_text(encoding="utf-8"))
        }
        self.assertEqual(workspaces, {lock.parent for lock in WORKSPACES})

    def test_release_reconcilers_converge_every_checked_lockfile(self) -> None:
        # A lockfile QA checks but a release reconciler skips is never
        # converged before a release build on that platform.
        expected = {lock.relative_to(ROOT).as_posix() for lock in WORKSPACES}
        windows = (ROOT / "scripts/windows/lib/cargo_locks.ps1").read_text(encoding="utf-8")
        linux = (ROOT / "scripts/linux/lib/cargo_locks.sh").read_text(encoding="utf-8")
        reconciled = {
            "windows": set(re.findall(r"Repair-KasKoldOneHostLock \$Root '[^']+' '[^']+' '([^']+)'", windows)),
            "linux": set(re.findall(r'kaskold_reconcile_one_host_lock "\$root" "[^"]+" "[^"]+" "([^"]+)"', linux)),
        }
        for platform, locks in reconciled.items():
            with self.subTest(platform=platform):
                self.assertEqual(locks, expected)


if __name__ == "__main__":
    unittest.main()
