#!/usr/bin/env python3
"""Assemble the kaskold.com, vault.kaskold.com and companion.kaskold.com static sites.

The Vault and Companion release runtimes are built straight into their site
directories by the same build entry points ``make vault-web`` and
``make companion`` use. The landing page is staged with the shared brand
assets. Each site then gets its LiteSpeed ``.htaccess``, a ``SHA256SUMS``
manifest and a reproducible zip for upload to Hostinger. Nothing is deployed.
"""
from __future__ import annotations

import argparse
from dataclasses import dataclass
import hashlib
import os
from pathlib import Path
import shutil
from string import Template
import subprocess
import sys
from types import ModuleType
import zipfile

WEBSITE = Path(__file__).resolve().parent
ROOT = WEBSITE.parent
WEB_BUILD_DIR = ROOT / "tools" / "build" / "web"
if str(WEB_BUILD_DIR) not in sys.path:
    sys.path.insert(0, str(WEB_BUILD_DIR))

import build_companion_runtime  # noqa: E402
import build_vault_runtime  # noqa: E402

OUT = ROOT / "target" / "website"
LANDING = WEBSITE / "kaskold.com"
HTACCESS = WEBSITE / "hosting" / "htaccess.in"
BRAND = ROOT / "branding" / "web"
BRAND_ASSETS = {"favicon.ico": "favicon.ico", "kaskold-mark-128.png": "img/kaskold-mark-128.png"}
CHECKSUMS = "SHA256SUMS"
ZIP_TIMESTAMP = (1980, 1, 1, 0, 0, 0)
ZIP_FILE_MODE = 0o100644 << 16


@dataclass(frozen=True)
class Site:
    host: str
    # Permissions-Policy allowlist for the camera: the apps scan QR codes.
    camera: str
    # The web runtime build module, or None for the static landing page.
    runtime: ModuleType | None = None


SITES = (
    Site("kaskold.com", "()"),
    Site("vault.kaskold.com", "(self)", build_vault_runtime),
    Site("companion.kaskold.com", "(self)", build_companion_runtime),
)


def build_app(runtime: ModuleType, directory: Path) -> None:
    """Build a release web runtime into ``directory``."""
    environment = {**os.environ, runtime.RUNTIME.site_env: str(directory)}
    command = [sys.executable, str(runtime.__file__), "--mode", "release"]
    subprocess.run(command, cwd=ROOT, env=environment, check=True)


def stage_landing(directory: Path) -> None:
    """Copy the landing page and the brand assets it serves."""
    shutil.rmtree(directory, ignore_errors=True)
    shutil.copytree(LANDING, directory)
    for source, served in BRAND_ASSETS.items():
        (directory / served).parent.mkdir(parents=True, exist_ok=True)
        shutil.copyfile(BRAND / source, directory / served)


def write_htaccess(site: Site, directory: Path) -> None:
    text = Template(HTACCESS.read_text(encoding="utf-8")).substitute(host=site.host, camera=site.camera)
    (directory / ".htaccess").write_text(text, encoding="utf-8", newline="\n")


def served_files(directory: Path) -> list[str]:
    """Every file the site serves, as sorted POSIX paths relative to its root."""
    files = (path.relative_to(directory).as_posix() for path in directory.rglob("*") if path.is_file())
    return sorted(name for name in files if name != CHECKSUMS)


def write_checksums(directory: Path) -> None:
    lines = [
        f"{hashlib.sha256((directory / name).read_bytes()).hexdigest()}  {name}\n"
        for name in served_files(directory)
    ]
    (directory / CHECKSUMS).write_text("".join(lines), encoding="utf-8", newline="\n")


def pack(directory: Path, archive: Path) -> None:
    """Zip the site with fixed timestamps and modes, so equal trees give equal bytes."""
    with zipfile.ZipFile(archive, "w", zipfile.ZIP_DEFLATED) as bundle:
        for name in [*served_files(directory), CHECKSUMS]:
            entry = zipfile.ZipInfo(name, ZIP_TIMESTAMP)
            entry.external_attr = ZIP_FILE_MODE
            entry.compress_type = zipfile.ZIP_DEFLATED
            bundle.writestr(entry, (directory / name).read_bytes())


def assemble(site: Site, out: Path) -> Path:
    directory = out / site.host
    if site.runtime is None:
        stage_landing(directory)
    else:
        build_app(site.runtime, directory)
    write_htaccess(site, directory)
    write_checksums(directory)
    archive = out / f"{site.host}.zip"
    pack(directory, archive)
    return archive


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--out", type=Path, default=OUT, help="Output directory (default: target/website)")
    parser.add_argument(
        "--site", action="append", choices=[site.host for site in SITES], help="Assemble only this site; repeatable"
    )
    args = parser.parse_args(argv)
    args.out.mkdir(parents=True, exist_ok=True)
    for site in SITES:
        if args.site is None or site.host in args.site:
            print(f"{site.host}: {assemble(site, args.out.resolve())}", flush=True)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
