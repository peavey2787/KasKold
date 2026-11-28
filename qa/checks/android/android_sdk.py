"""Find the user home and the Android SDK holding API 37, as the Android build does."""
from __future__ import annotations

import os
from pathlib import Path
import re
import sys

IS_WINDOWS = os.name == "nt" or sys.platform.startswith("win")
API_LEVEL = 37
SYSTEM_SDKS = (
    Path("/mnt/Extra/android-dev/sdk"),
    Path("/opt/android-sdk"),
    Path("/usr/local/android-sdk"),
    Path("/usr/local/lib/android/sdk"),
    Path("/usr/lib/android-sdk"),
)


def user_home() -> Path | None:
    """Resolve a user home without assuming pathlib can query the host shell.

    Native Windows/MSYS Python can fail Path.home() when USERPROFILE is absent
    even though HOME is available. Prefer explicit environment homes and only
    fall back to pathlib. Callers must treat a missing home as optional.
    """
    for key in ("USERPROFILE", "HOME"):
        value = os.environ.get(key)
        if value:
            return Path(value).expanduser()
    if IS_WINDOWS:
        drive = os.environ.get("HOMEDRIVE", "")
        tail = os.environ.get("HOMEPATH", "")
        if drive and tail:
            return Path(drive + tail)
    try:
        return Path.home()
    except (OSError, RuntimeError):
        return None


def local_sdk_dir(app: Path) -> Path | None:
    """The `sdk.dir` an Android project's local.properties names, if any."""
    properties = app / "local.properties"
    if not properties.is_file():
        return None
    for raw in properties.read_text(encoding="utf-8", errors="replace").splitlines():
        key, separator, value = raw.strip().partition("=")
        if separator and key.strip() == "sdk.dir" and not key.startswith(("#", "!")):
            decoded = value.strip().replace(r"\ ", " ").replace(r"\:", ":").replace(r"\\", "\\")
            return Path(os.path.expanduser(decoded))
    return None


def platform_api(platform: Path) -> int | None:
    """The API level of an SDK platform directory such as android-37 or android-37.0."""
    properties = platform / "source.properties"
    if properties.is_file():
        text = properties.read_text(encoding="utf-8", errors="replace")
        declared = re.search(r"(?m)^AndroidVersion\.ApiLevel\s*=\s*(\d+)(?:\.\d+)?\s*$", text)
        if declared:
            return int(declared.group(1))
    named = re.fullmatch(r"android-(\d+)(?:\.\d+)?", platform.name)
    return int(named.group(1)) if named else None


def api_jar(root: Path) -> Path | None:
    """The android.jar of the API 37 platform under an SDK root."""
    platforms = root / "platforms"
    if not platforms.is_dir():
        return None
    for candidate in sorted(platforms.glob("android-*")):
        jar = candidate / "android.jar"
        if jar.is_file() and platform_api(candidate) == API_LEVEL:
            return jar
    return None


def sdk_candidates(app: Path) -> list[Path]:
    """Where the SDK may live, in the order the Android build scripts search."""
    named = (os.environ.get(key) for key in ("KASKOLD_ANDROID_SDK_ROOT", "ANDROID_SDK_ROOT", "ANDROID_HOME"))
    candidates = [Path(value).expanduser() for value in named if value]
    local = local_sdk_dir(app)
    if local is not None:
        candidates.append(local)
    local_app_data = os.environ.get("LOCALAPPDATA")
    if local_app_data:
        candidates.append(Path(local_app_data) / "Android/Sdk")
    home = user_home()
    if home is not None:
        candidates += [home / "AppData/Local/Android/Sdk", home / "Android/Sdk", home / "Android/sdk", home / ".android/sdk"]
    return candidates + list(SYSTEM_SDKS)


def sdk_root(app: Path) -> Path | None:
    """The first SDK root that holds API 37."""
    seen: set[Path] = set()
    for candidate in sdk_candidates(app):
        try:
            resolved = candidate.resolve()
        except OSError:
            resolved = candidate
        if resolved not in seen and api_jar(resolved) is not None:
            return resolved
        seen.add(resolved)
    return None


def platform_tool(sdk: Path, name: str) -> Path | None:
    """An executable from the SDK's platform-tools, such as adb."""
    tool = sdk / "platform-tools" / (f"{name}.exe" if IS_WINDOWS else name)
    return tool if tool.is_file() else None
