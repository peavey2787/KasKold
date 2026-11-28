#!/usr/bin/env python3
"""The kaskold.com sites assemble into self-contained, reproducible upload bundles."""
from __future__ import annotations

from hashlib import sha256
from html.parser import HTMLParser
import importlib.util
from pathlib import Path
import sys
import tempfile
from typing import Any
import unittest
from unittest import mock
import zipfile

ROOT = Path(__file__).resolve().parents[4]
ASSEMBLE = ROOT / "website" / "assemble.py"


def load_assembler() -> Any:
    spec = importlib.util.spec_from_file_location("kaskold_website_assemble", ASSEMBLE)
    assert spec is not None and spec.loader is not None
    module = importlib.util.module_from_spec(spec)
    sys.modules[spec.name] = module
    spec.loader.exec_module(module)
    return module


assemble = load_assembler()
LANDING = assemble.SITES[0]


class LocalReferences(HTMLParser):
    """Collect the page's same-site href/src references."""

    def __init__(self) -> None:
        super().__init__()
        self.references: list[str] = []

    def handle_starttag(self, tag: str, attrs: list[tuple[str, str | None]]) -> None:
        for name, value in attrs:
            if name in {"href", "src"} and value and "://" not in value and not value.startswith("#"):
                self.references.append(value)


class WebsiteAssemblyTests(unittest.TestCase):
    def setUp(self) -> None:
        scratch = tempfile.TemporaryDirectory()
        self.addCleanup(scratch.cleanup)
        self.out = Path(scratch.name)

    def test_landing_page_links_resolve_inside_the_staged_site(self) -> None:
        directory = self.out / LANDING.host
        assemble.stage_landing(directory)
        parser = LocalReferences()
        parser.feed((directory / "index.html").read_text(encoding="utf-8"))
        self.assertIn("css/site.css", parser.references)
        for reference in parser.references:
            self.assertTrue((directory / reference).is_file(), reference)

    def test_landing_page_offers_both_apps_and_states_the_secure_boot_exception(self) -> None:
        page = (assemble.LANDING / "index.html").read_text(encoding="utf-8")
        self.assertIn('href="https://vault.kaskold.com/"', page)
        self.assertIn('href="https://companion.kaskold.com/"', page)
        self.assertIn("Secure Boot is not enabled", page)
        self.assertIn("PRIVACY_NOTICE.md", page)
        self.assertNotIn("<script", page)

    def test_htaccess_grants_the_camera_only_to_the_apps(self) -> None:
        policies = {}
        for site in assemble.SITES:
            directory = self.out / site.host
            directory.mkdir()
            assemble.write_htaccess(site, directory)
            text = (directory / ".htaccess").read_text(encoding="utf-8")
            self.assertIn(f"# KasKold static site: {site.host}", text)
            self.assertIn('<FilesMatch "\\.html$">', text)
            self.assertIn("frame-ancestors 'none'", text)
            self.assertNotIn("${", text)
            policies[site.host] = text
        self.assertIn("camera=(),", policies["kaskold.com"])
        self.assertIn("camera=(self),", policies["vault.kaskold.com"])
        self.assertIn("camera=(self),", policies["companion.kaskold.com"])

    def test_checksums_cover_every_served_file_but_themselves(self) -> None:
        directory = self.out / "site"
        (directory / "nested").mkdir(parents=True)
        (directory / "index.html").write_bytes(b"page")
        (directory / "nested" / "app.js").write_bytes(b"code")
        assemble.write_checksums(directory)
        lines = (directory / assemble.CHECKSUMS).read_text(encoding="utf-8").splitlines()
        self.assertEqual([line.split("  ")[1] for line in lines], ["index.html", "nested/app.js"])
        self.assertEqual(lines[0].split("  ")[0], sha256(b"page").hexdigest())

    def test_bundles_are_byte_identical_for_equal_trees(self) -> None:
        archives = []
        for name in ("first", "second"):
            directory = self.out / name
            directory.mkdir()
            (directory / "index.html").write_bytes(b"page")
            assemble.write_checksums(directory)
            archive = self.out / f"{name}.zip"
            assemble.pack(directory, archive)
            archives.append(archive.read_bytes())
        self.assertEqual(archives[0], archives[1])
        with zipfile.ZipFile(self.out / "first.zip") as bundle:
            self.assertEqual(bundle.namelist(), ["index.html", assemble.CHECKSUMS])
            self.assertEqual(bundle.getinfo("index.html").date_time, assemble.ZIP_TIMESTAMP)

    def test_apps_build_their_release_runtime_into_the_site_directory(self) -> None:
        vault = assemble.SITES[1]
        with mock.patch.object(assemble.subprocess, "run") as run:
            assemble.build_app(vault.runtime, self.out / vault.host)
        command = run.call_args.args[0]
        self.assertEqual(command[1:], [str(vault.runtime.__file__), "--mode", "release"])
        environment = run.call_args.kwargs["env"]
        self.assertEqual(environment[vault.runtime.RUNTIME.site_env], str(self.out / vault.host))
        self.assertTrue(run.call_args.kwargs["check"])

    def test_site_selection_assembles_only_the_named_sites(self) -> None:
        with mock.patch.object(assemble, "assemble", return_value=self.out / "x.zip") as build:
            self.assertEqual(assemble.main(["--out", str(self.out), "--site", "kaskold.com"]), 0)
        self.assertEqual([call.args[0].host for call in build.call_args_list], ["kaskold.com"])


if __name__ == "__main__":
    unittest.main()
