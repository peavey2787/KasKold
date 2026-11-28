"""The parity gate refuses stale paths, unbacked numbers and unaccounted firmware flags."""
from __future__ import annotations

import copy
from pathlib import Path
import sys
import tempfile
from typing import Any
import unittest

ROOT = Path(__file__).resolve().parents[4]
sys.path.insert(0, str(ROOT / "qa/checks"))

from architecture.core.contracts import parity_contract as gate  # noqa: E402

HARDWARE = """[package]
name = "kaskold-hardware"
version = "2.0.0"

[features]
m5stack = []
"""
CONSTANTS = "pub const MAX_OUTPUTS: usize = 8;\npub const MAX_FRAMES: usize = 64;\n"
VECTORS = '"' + "ab" * 32 + '"\n"' + "cd" * 32 + '"\n'


def contract() -> dict[str, Any]:
    return {
        "schema_version": 1,
        "status_values": {"parity": "same"},
        "numeric_status_values": {"parity": "same", "parity_or_stronger": "at least"},
        "refactored_target": {"package_version": "2.0.0"},
        "original_firmware_feature_flags": ["m5stack", "ov5640-af"],
        "features": [
            {
                "id": "signer.local",
                "current": {"owners": ["shared-signer"], "paths": ["crates/shared-signer/src/lib.rs"], "status": "parity"},
            },
            {
                "id": "signer.portal",
                "current": {
                    "owners": ["kaspa-portal", "shared-signer"],
                    "paths": ["kaspa-portal/src/transaction/model/constants.rs"],
                    "status": "parity",
                },
            },
        ],
        "numeric_capabilities": [
            {
                "id": "transaction.max_outputs",
                "current": 8,
                "current_paths": ["kaspa-portal/src/transaction/model"],
                "current_evidence": [
                    {"path": "kaspa-portal/src/transaction/model/constants.rs", "pattern": r"pub const MAX_OUTPUTS: usize = ([0-9_]+);"}
                ],
                "status": "parity",
            },
            {
                "id": "frames.pair",
                "current": {"min": 8, "max": 64},
                "current_paths": ["kaspa-portal/src/transaction/model/constants.rs"],
                "current_evidence": [
                    {"path": "kaspa-portal/src/transaction/model/constants.rs", "pattern": r"pub const MAX_\w+: usize = ([0-9]+);"}
                ],
                "status": "parity",
            },
            {
                "id": "boot.vectors",
                "current_minimum": 2,
                "current_paths": ["kaspa-portal/src/transaction/sighash"],
                "current_evidence": [{"path": "kaspa-portal/src/transaction/sighash", "count": r'"[0-9a-f]{64}"'}],
                "status": "parity_or_stronger",
            },
        ],
        "known_parity_deltas": [
            {
                "id": "firmware.retired",
                "disposition": "accepted_removal",
                "firmware_feature_flags": ["ov5640-af"],
                "features": ["companion.zk_oracle"],
            }
        ],
    }


class ParityContractGate(unittest.TestCase):
    def setUp(self) -> None:
        scratch = tempfile.TemporaryDirectory()
        self.addCleanup(scratch.cleanup)
        self.root = Path(scratch.name) / "repo"
        self.portal = Path(scratch.name) / "portal/src"
        files = {
            self.root / "apps/kaskold-hardware/Cargo.toml": HARDWARE,
            self.root / "crates/shared-signer/Cargo.toml": '[package]\nname = "shared-signer"\n',
            self.root / "crates/shared-signer/src/lib.rs": "",
            self.portal / "transaction/model/constants.rs": CONSTANTS,
            self.portal / "transaction/sighash/unit_tests/vectors.rs": VECTORS,
        }
        for path, text in files.items():
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_text(text, encoding="utf-8")
        self.contract = contract()

    def errors(self) -> list[str]:
        return gate.verify(self.contract, self.root, self.portal)

    def numeric(self, capability_id: str) -> dict[str, Any]:
        return next(n for n in self.contract["numeric_capabilities"] if n["id"] == capability_id)

    def test_a_contract_that_matches_the_code_passes(self) -> None:
        self.assertEqual(self.errors(), [])

    def test_the_repository_contract_resolves_against_the_locked_portal(self) -> None:
        self.assertEqual(gate.check(ROOT), [])

    def test_a_path_that_moved_is_refused(self) -> None:
        self.contract["features"][0]["current"]["paths"] = ["crates/shared-signer/src/qr_frame.rs"]
        self.assertEqual(
            self.errors(),
            ["parity contract: signer.local names crates/shared-signer/src/qr_frame.rs, which does not exist"],
        )

    def test_owners_must_be_packages_or_paths_and_name_portal_exactly_when_used(self) -> None:
        self.contract["features"][0]["current"]["owners"] = ["offline-signer-legacy"]
        self.contract["features"][1]["current"]["owners"] = ["shared-signer"]
        self.assertEqual(
            self.errors(),
            [
                "parity contract: signer.local owner offline-signer-legacy is neither a workspace package nor a path",
                "parity contract: signer.portal must list kaspa-portal as an owner exactly when a path is in Kaspa Portal",
            ],
        )

    def test_a_number_the_code_does_not_hold_is_refused(self) -> None:
        self.numeric("transaction.max_outputs")["current"] = 32
        self.assertEqual(self.errors(), ["parity contract: transaction.max_outputs claims [32], the code holds [8]"])

    def test_every_value_of_a_compound_claim_needs_evidence(self) -> None:
        self.numeric("frames.pair")["current"] = {"min": 1, "max": 64}
        self.assertIn("frames.pair claims [1, 64], the code holds [8, 64]", self.errors()[0])

    def test_a_minimum_is_met_by_the_counted_evidence(self) -> None:
        self.numeric("boot.vectors")["current_minimum"] = 3
        self.assertEqual(self.errors(), ["parity contract: boot.vectors claims at least 3, the code holds 2"])

    def test_evidence_must_exist_match_and_sit_inside_current_paths(self) -> None:
        numeric = self.numeric("transaction.max_outputs")
        original = copy.deepcopy(numeric["current_evidence"])
        cases = {
            "evidence crates/shared-signer/src/lib.rs is outside its current_paths": [
                {"path": "crates/shared-signer/src/lib.rs", "pattern": "x"}
            ],
            "evidence kaspa-portal/src/transaction/model/gone.rs does not exist": [
                {"path": "kaspa-portal/src/transaction/model/gone.rs", "pattern": "x"}
            ],
            "evidence matches nothing in kaspa-portal/src/transaction/model/constants.rs": [
                {"path": original[0]["path"], "pattern": r"MAX_INPUTS: usize = ([0-9]+);"}
            ],
        }
        for message, evidence in cases.items():
            with self.subTest(message=message):
                numeric["current_evidence"] = evidence
                self.assertEqual(self.errors(), [f"parity contract: transaction.max_outputs {message}"])

    def test_a_number_without_evidence_is_refused(self) -> None:
        del self.numeric("boot.vectors")["current_evidence"]
        self.assertEqual(self.errors(), ["parity contract: boot.vectors has no current_evidence"])

    def test_every_original_firmware_flag_is_kept_or_an_accepted_removal(self) -> None:
        self.contract["original_firmware_feature_flags"].append("imu-dump")
        self.contract["known_parity_deltas"][0]["firmware_feature_flags"].append("m5stack")
        self.assertEqual(
            self.errors(),
            [
                "parity contract: original firmware flag imu-dump is neither a hardware feature nor an accepted removal",
                "parity contract: firmware flag m5stack is listed as removed but still exists",
            ],
        )

    def test_a_removed_feature_cannot_also_be_listed_as_active(self) -> None:
        self.contract["known_parity_deltas"][0]["features"] = ["signer.local"]
        self.assertEqual(
            self.errors(),
            ["parity contract: firmware.retired removes signer.local, which is still listed as a feature"],
        )

    def test_ids_statuses_version_and_schema_are_checked(self) -> None:
        self.contract["features"][1]["id"] = "signer.local"
        self.contract["features"][0]["current"]["status"] = "maybe"
        self.numeric("boot.vectors")["status"] = "stronger"
        self.contract["refactored_target"]["package_version"] = "1.0.7"
        self.assertEqual(
            self.errors(),
            [
                "parity contract: id signer.local is used more than once",
                "parity contract: signer.local has undeclared status 'maybe'",
                "parity contract: boot.vectors has undeclared status 'stronger'",
                "parity contract: refactored_target 1.0.7 does not match apps/kaskold-hardware/Cargo.toml version 2.0.0",
            ],
        )
        self.contract["schema_version"] = 2
        self.assertEqual(self.errors(), ["parity contract: schema_version must be 1"])


if __name__ == "__main__":
    unittest.main()
