"""The Android QA gates find the API 37 SDK wherever the Android build finds it."""
from __future__ import annotations

import os
from pathlib import Path
import sys
import tempfile
import unittest
from unittest import mock

ROOT = Path(__file__).resolve().parents[4]
sys.path.insert(0, str(ROOT / "qa/checks/android"))

import android_sdk  # noqa: E402


def platform(sdk: Path, name: str, api_level: str | None) -> Path:
    directory = sdk / "platforms" / name
    directory.mkdir(parents=True)
    (directory / "android.jar").write_bytes(b"")
    if api_level is not None:
        (directory / "source.properties").write_text(f"AndroidVersion.ApiLevel={api_level}\n", encoding="utf-8")
    return directory


class AndroidSdkTests(unittest.TestCase):
    def setUp(self) -> None:
        scratch = tempfile.TemporaryDirectory()
        self.addCleanup(scratch.cleanup)
        self.root = Path(scratch.name)
        self.app = self.root / "app"
        self.app.mkdir()

    def find(self, environment: dict[str, str]) -> Path | None:
        with (
            mock.patch.dict(os.environ, environment, clear=True),
            mock.patch.object(android_sdk, "SYSTEM_SDKS", ()),
            mock.patch.object(android_sdk.Path, "home", side_effect=RuntimeError("no home")),
        ):
            return android_sdk.sdk_root(self.app)

    def test_the_windows_local_app_data_sdk_is_found(self) -> None:
        sdk = self.root / "LocalAppData/Android/Sdk"
        platform(sdk, "android-37.0", "37.0")
        self.assertEqual(self.find({"LOCALAPPDATA": str(self.root / "LocalAppData")}), sdk.resolve())

    def test_the_windows_profile_sdk_is_found_without_local_app_data(self) -> None:
        sdk = self.root / "profile/AppData/Local/Android/Sdk"
        platform(sdk, "android-37", None)
        self.assertEqual(self.find({"USERPROFILE": str(self.root / "profile")}), sdk.resolve())

    def test_a_named_root_wins_and_an_sdk_without_api_37_is_passed_over(self) -> None:
        older = self.root / "older"
        platform(older, "android-36", "36")
        named = self.root / "named"
        platform(named, "android-37.0", "37.0")
        environment = {"ANDROID_HOME": str(older), "KASKOLD_ANDROID_SDK_ROOT": str(named)}
        self.assertEqual(self.find(environment), named.resolve())
        self.assertIsNone(self.find({"ANDROID_HOME": str(older)}))

    def test_the_declared_api_level_outranks_the_directory_name(self) -> None:
        self.assertEqual(android_sdk.platform_api(platform(self.root, "android-37.0", "37.0")), 37)
        self.assertEqual(android_sdk.platform_api(platform(self.root, "android-preview", "37")), 37)
        self.assertEqual(android_sdk.platform_api(platform(self.root, "android-37", "36")), 36)
        self.assertIsNone(android_sdk.platform_api(platform(self.root, "android-preview-2", None)))

    def test_local_properties_names_the_sdk_and_comments_are_ignored(self) -> None:
        sdk = self.root / "with space/sdk"
        platform(sdk, "android-37", "37")
        escaped = str(sdk).replace("\\", "\\\\").replace(":", "\\:").replace(" ", "\\ ")
        (self.app / "local.properties").write_text(f"#sdk.dir=/nowhere\nsdk.dir={escaped}\n", encoding="utf-8")
        self.assertEqual(android_sdk.local_sdk_dir(self.app), sdk)
        self.assertEqual(self.find({}), sdk.resolve())

    def test_platform_tools_are_found_by_platform_name(self) -> None:
        name = "adb.exe" if android_sdk.IS_WINDOWS else "adb"
        self.assertIsNone(android_sdk.platform_tool(self.root, "adb"))
        (self.root / "platform-tools").mkdir()
        (self.root / "platform-tools" / name).write_bytes(b"")
        self.assertEqual(android_sdk.platform_tool(self.root, "adb"), self.root / "platform-tools" / name)


if __name__ == "__main__":
    unittest.main()
