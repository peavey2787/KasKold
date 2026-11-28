#!/usr/bin/env python3
"""Run Android API-37 connected instrumentation tests when a device is available."""
from __future__ import annotations

import os
from pathlib import Path
import shutil
import subprocess
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))

from android_sdk import platform_tool, sdk_root  # noqa: E402

ROOT = Path(__file__).resolve().parents[3]
APP = ROOT / "apps/kaskold-companion-android"
SKIP = 77


def connected_device(adb: str) -> str | None:
    result = subprocess.run([adb, "devices"], text=True, capture_output=True, timeout=30)
    if result.returncode:
        return None
    for line in result.stdout.splitlines()[1:]:
        fields = line.split()
        if len(fields) >= 2 and fields[1] == "device":
            return fields[0]
    return None


def main() -> int:
    gradle = shutil.which(os.environ.get("GRADLE_BIN", "gradle"))
    sdk = sdk_root(APP)
    if sdk is None:
        print("SKIP: Android instrumentation requires an Android SDK containing API 37.")
        return SKIP
    adb = shutil.which("adb") or platform_tool(sdk, "adb")
    if not gradle or not adb:
        print("SKIP: Android instrumentation requires Gradle and adb.")
        return SKIP
    serial = os.environ.get("ANDROID_SERIAL") or connected_device(str(adb))
    if not serial:
        print("SKIP: no authorized Android device/emulator is attached for connectedDebugAndroidTest.")
        return SKIP
    environment = os.environ.copy()
    environment.update(ANDROID_SERIAL=serial, ANDROID_SDK_ROOT=str(sdk), ANDROID_HOME=str(sdk))
    command = [gradle, "--project-dir", str(APP), "--no-daemon", ":app:connectedDebugAndroidTest"]
    result = subprocess.run(command, cwd=ROOT, env=environment)
    if result.returncode:
        return result.returncode
    print(f"PASS: Android connected instrumentation suite on {serial}.")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
