#!/usr/bin/env python3
"""Release readiness refuses entropy evidence that is unpinned, unreproducible or too weak."""
from __future__ import annotations

import json
from pathlib import Path
import shutil
import sys
import tempfile
from typing import Any
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import entropy_evidence_fixture as fixture  # noqa: E402

gate = fixture.gate


class EntropyCharacterizationGate(unittest.TestCase):
    pristine: Path

    @classmethod
    def setUpClass(cls) -> None:
        scratch = tempfile.TemporaryDirectory()
        cls.addClassCleanup(scratch.cleanup)
        cls.pristine = Path(scratch.name) / "pristine"
        fixture.build(cls.pristine)

    def setUp(self) -> None:
        scratch = tempfile.TemporaryDirectory()
        self.addCleanup(scratch.cleanup)
        self.root = Path(scratch.name) / "repo"
        shutil.copytree(self.pristine, self.root)
        self.evidence = self.root / "entropy-characterization"

    def summary(self, source: str) -> dict[str, Any]:
        loaded: dict[str, Any] = json.loads(fixture.summary_path(self.root, source).read_text(encoding="utf-8"))
        return loaded

    def errors_after(self, source: str, summary: dict[str, Any]) -> list[str]:
        fixture.write_summary(self.root, source, summary)
        return gate.verify(self.evidence)

    def test_reproducible_pinned_evidence_passes(self) -> None:
        self.assertEqual(gate.verify(self.evidence), [])
        self.assertEqual(gate.camera_window_bits(self.summary("e12")), fixture.ENTROPY * 7 * 320 * 240)

    def test_each_source_must_have_a_passing_assessment(self) -> None:
        shutil.rmtree(fixture.summary_path(self.root, "wdev").parent)
        self.assertEqual(
            gate.verify(self.evidence),
            ["entropy characterization: no passing wdev assessment under entropy-characterization/results"],
        )

    def test_the_tool_must_be_the_pinned_build(self) -> None:
        summary = self.summary("wdev")
        summary["tool"]["commit"] = "0" * 40
        errors = self.errors_after("wdev", summary)
        self.assertIn("must be assessed by kaskold-nist-90b:v1.1.8 built from the pinned commit", errors[0])

    def test_datasets_must_re_derive_from_the_committed_capture(self) -> None:
        summary = self.summary("e12")
        summary["restart"]["sha256"] = "0" * 64
        errors = self.errors_after("e12", summary)
        self.assertIn("dataset digests do not match capture entropy-characterization/data/e12-fixture", errors[0])

    def test_a_missing_capture_is_refused(self) -> None:
        shutil.rmtree(self.evidence / "data" / "wdev-fixture")
        errors = gate.verify(self.evidence)
        self.assertIn("capture 'entropy-characterization/data/wdev-fixture' is not committed", errors[0])

    def test_every_assessment_needs_a_positive_min_entropy(self) -> None:
        summary = self.summary("wdev")
        summary["datasets"]["wdev-spacing-40"][gate.ASSESSED] = 0
        errors = self.errors_after("wdev", summary)
        self.assertIn("wdev-spacing-40 has no positive assessed min-entropy", errors[0])

    def test_one_camera_window_must_cover_a_256_bit_seed(self) -> None:
        summary = self.summary("e12")
        summary["datasets"]["e12-delta-columns"][gate.ASSESSED] = 0.0004
        errors = self.errors_after("e12", summary)
        self.assertIn("assesses at 215.0 bits, below the 256-bit seed", errors[0])

    def test_the_camera_bound_needs_the_restart_validation(self) -> None:
        summary = self.summary("e12")
        summary["restart"][gate.VALIDATED] = None
        self.assertIn("a validated restart assessment", self.errors_after("e12", summary)[0])

    def test_an_unknown_schema_is_refused(self) -> None:
        summary = self.summary("e12")
        summary["schema"] = "other"
        self.assertIn("schema must be kaskold-entropy-assessment-1", self.errors_after("e12", summary)[0])


if __name__ == "__main__":
    unittest.main()
