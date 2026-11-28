"""The coverage-target manifest names live functions, tests that call them and counts it holds."""
from __future__ import annotations

import json
from pathlib import Path
import re
from typing import Any
import unittest

ROOT = Path(__file__).resolve().parents[4]
MANIFEST = ROOT / "qa/contracts/coverage/online_watcher_coverage_targets.json"
LISTS = ("targets", "parser_targets", "transaction_construction_targets")
SCHEMA_VERSION = 3
REQUIREMENTS = {
    "parser_estimated_source_lines": "minimum_parser_line_gain",
    "parser_function_targets": "minimum_parser_function_targets",
    "transaction_construction_targets": "minimum_transaction_boundary_targets",
    "warning_targets": "minimum_warning_targets",
    "zero_function_targets": "minimum_zero_function_targets",
}


def source(path: str) -> str:
    return (ROOT / path).read_text(encoding="utf-8")


def defines(text: str, function: str) -> bool:
    """`function` is `name` or `Type::name`; both parts are defined in `text`."""
    *owners, name = function.split("::")
    defined = re.search(rf"\bfn\s+{name}\b", text)
    return bool(defined) and all(re.search(rf"\b(struct|enum|impl(<[^>]*>)?)\s+{owner}\b", text) for owner in owners)


def calls(text: str, function: str) -> bool:
    """A seam exercises a method through its type, or a free function by calling it."""
    *owners, name = function.split("::")
    if owners:
        return bool(re.search(rf"\b{owners[-1]}\s*(::|\{{|\()", text))
    return bool(re.search(rf"\b{name}\s*(::<[^>]*>)?\s*\(", text))


def entry_errors(entry: dict[str, Any]) -> list[str]:
    label = f"{entry['function']} ({entry['path']})"
    if not (ROOT / entry["path"]).is_file():
        return [f"{label}: path does not exist"]
    errors = [] if defines(source(entry["path"]), entry["function"]) else [f"{label}: not defined in its path"]
    if not entry["test_seams"]:
        errors.append(f"{label}: has no test seam")
    for seam in entry["test_seams"]:
        if not (ROOT / seam).is_file():
            errors.append(f"{label}: seam {seam} does not exist")
        elif not calls(source(seam), entry["function"]):
            errors.append(f"{label}: seam {seam} never calls it")
    return errors


def computed_summary(document: dict[str, Any]) -> dict[str, int]:
    return {
        "parser_estimated_source_lines": sum(t["estimated_source_lines"] for t in document["parser_targets"]),
        "parser_function_targets": len(document["parser_targets"]),
        "transaction_construction_targets": len(document["transaction_construction_targets"]),
        "warning_targets": sum(t["baseline_status"] == "warning" for t in document["targets"]),
        "zero_function_targets": len(document["targets"]),
    }


class OnlineWatcherCoverageTargetsTests(unittest.TestCase):
    document: dict[str, Any]

    @classmethod
    def setUpClass(cls) -> None:
        cls.document = json.loads(MANIFEST.read_text(encoding="utf-8"))

    def test_schema_version(self) -> None:
        self.assertEqual(self.document["schema_version"], SCHEMA_VERSION)

    def test_every_target_is_defined_and_called_by_its_seams(self) -> None:
        errors = [error for key in LISTS for entry in self.document[key] for error in entry_errors(entry)]
        self.assertEqual(errors, [])

    def test_no_target_is_listed_twice(self) -> None:
        for key in LISTS:
            with self.subTest(list=key):
                pairs = [(entry["function"], entry["path"]) for entry in self.document[key]]
                self.assertEqual(len(pairs), len(set(pairs)))

    def test_the_summary_is_what_the_lists_hold(self) -> None:
        self.assertEqual(self.document["summary"], computed_summary(self.document))

    def test_the_lists_meet_every_requirement(self) -> None:
        summary = computed_summary(self.document)
        self.assertEqual(set(self.document["requirements"]), set(REQUIREMENTS.values()))
        for count, requirement in REQUIREMENTS.items():
            with self.subTest(requirement=requirement):
                self.assertGreaterEqual(summary[count], self.document["requirements"][requirement])

    def test_the_checks_refuse_a_moved_function_and_a_seam_that_never_calls_it(self) -> None:
        self.assertFalse(defines("pub fn other() {}", "prepare_from_utxos"))
        self.assertFalse(defines("impl Other { fn spec() {} }", "BeneficiarySweepPlan::spec"))
        self.assertTrue(defines("impl BeneficiarySweepPlan { fn spec() {} }", "BeneficiarySweepPlan::spec"))
        self.assertFalse(calls("// prepare_from_utxos is covered elsewhere", "prepare_from_utxos"))
        self.assertTrue(calls("let plan = prepare_from_utxos(&utxos);", "prepare_from_utxos"))


if __name__ == "__main__":
    unittest.main()
