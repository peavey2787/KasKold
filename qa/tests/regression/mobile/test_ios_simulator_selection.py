#!/usr/bin/env python3
"""The iOS test destination names one simulator on one architecture."""

from __future__ import annotations

import importlib.util
from pathlib import Path
import sys
import unittest

ROOT = Path(__file__).resolve().parents[4]
SPEC = importlib.util.spec_from_file_location("select_simulator", ROOT / "tools/build/ios/select_simulator.py")
assert SPEC and SPEC.loader
SELECTOR = importlib.util.module_from_spec(SPEC)
sys.modules[SPEC.name] = SELECTOR
SPEC.loader.exec_module(SELECTOR)

RUNTIME_26 = "com.apple.CoreSimulator.SimRuntime.iOS-26-5"
RUNTIME_18 = "com.apple.CoreSimulator.SimRuntime.iOS-18-4"


def device(name: str, udid: str, available: bool = True) -> dict[str, object]:
    return {"name": name, "udid": udid, "isAvailable": available}


class SimulatorSelectionTests(unittest.TestCase):
    def test_the_destination_pins_the_host_architecture(self) -> None:
        payload = {"devices": {RUNTIME_26: [device("iPhone 17 Pro", "A")]}}
        self.assertEqual(
            SELECTOR.select_destination(payload, "arm64"),
            "platform=iOS Simulator,id=A,arch=arm64",
        )
        self.assertEqual(
            SELECTOR.select_destination(payload, "x86_64"),
            "platform=iOS Simulator,id=A,arch=x86_64",
        )

    def test_a_preferred_iphone_on_its_newest_runtime_wins(self) -> None:
        payload = {
            "devices": {
                RUNTIME_18: [device("iPhone 16 Pro", "OLD"), device("iPhone 17", "OTHER")],
                RUNTIME_26: [device("iPhone 16 Pro", "NEW")],
            }
        }
        self.assertEqual(SELECTOR.select_destination(payload, "arm64"), "platform=iOS Simulator,id=NEW,arch=arm64")

    def test_without_a_preferred_iphone_the_newest_runtime_wins(self) -> None:
        payload = {
            "devices": {
                RUNTIME_18: [device("iPhone 12", "OLD")],
                RUNTIME_26: [device("iPhone 13", "NEW"), device("iPad Pro", "TABLET")],
            }
        }
        self.assertEqual(SELECTOR.select_destination(payload, "arm64"), "platform=iOS Simulator,id=NEW,arch=arm64")

    def test_unavailable_devices_and_non_ios_runtimes_are_refused(self) -> None:
        payload = {
            "devices": {
                RUNTIME_26: [device("iPhone 17 Pro", "GONE", available=False)],
                "com.apple.CoreSimulator.SimRuntime.watchOS-11-0": [device("iPhone 17 Pro", "WATCH")],
            }
        }
        with self.assertRaisesRegex(ValueError, "no available iPhone simulator"):
            SELECTOR.select_destination(payload, "arm64")


if __name__ == "__main__":
    unittest.main()
