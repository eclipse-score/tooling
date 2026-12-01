# *******************************************************************************
# Copyright (c) 2026 Contributors to the Eclipse Foundation
#
# See the NOTICE file(s) distributed with this work for additional
# information regarding copyright ownership.
#
# This program and the accompanying materials are made available under the
# terms of the Apache License Version 2.0 which is available at
# https://www.apache.org/licenses/LICENSE-2.0
#
# SPDX-License-Identifier: Apache-2.0
# *******************************************************************************
"""Tests for the GitHub Pages publish tree finalization."""

import json
import tempfile
import unittest
from pathlib import Path

import publish_tree

URL = "https://example.github.io/tooling"


def _tree(root: Path, *versions: str) -> Path:
    for version in versions:
        (root / version).mkdir(parents=True)
        (root / version / "index.html").write_text(version, encoding="utf-8")
    return root


class PublishTreeTest(unittest.TestCase):
    """Stable alias and switcher.json for a set of published versions."""

    def setUp(self):
        self._tmp = tempfile.TemporaryDirectory()
        self.addCleanup(self._tmp.cleanup)
        self.root = Path(self._tmp.name)

    def _run(self, *versions: str) -> list[dict]:
        _tree(self.root, *versions)
        publish_tree.main(["--publish-dir", str(self.root), "--repo-url", URL])
        return json.loads((self.root / "switcher.json").read_text(encoding="utf-8"))

    def test_stable_is_newest_release_even_if_current_build_is_older(self):
        # A hotfix tag deploy must not move stable back to the older line.
        self._run("v2.0.0", "v1.10.0", "v1.9.2")
        self.assertEqual((self.root / "stable" / "index.html").read_text(encoding="utf-8"), "v2.0.0")

    def test_versions_sort_numerically(self):
        names = [e["name"] for e in self._run("v1.9.0", "v1.10.0", "v1.2.0")]
        self.assertEqual(names, ["stable", "v1.10.0", "v1.9.0", "v1.2.0"])

    def test_prerelease_never_becomes_stable(self):
        self._run("v1.0.0", "v2.0.0-rc1")
        self.assertEqual((self.root / "stable" / "index.html").read_text(encoding="utf-8"), "v1.0.0")

    def test_switcher_lists_only_existing_versions(self):
        names = [e["name"] for e in self._run("v1.0.0")]
        self.assertNotIn("latest", names)

    def test_latest_listed_when_published(self):
        entries = self._run("latest", "v1.0.0")
        self.assertEqual(entries[0], {"name": "latest", "version": "latest", "url": f"{URL}/latest/"})
        stable = next(e for e in entries if e["name"] == "stable")
        self.assertTrue(stable["preferred"])

    def test_no_release_means_no_stable(self):
        names = [e["name"] for e in self._run("latest")]
        self.assertEqual(names, ["latest"])
        self.assertFalse((self.root / "stable").exists())


if __name__ == "__main__":
    unittest.main()
