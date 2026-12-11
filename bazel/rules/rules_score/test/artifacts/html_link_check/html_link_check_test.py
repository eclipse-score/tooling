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
"""Tests of the HTML link checker."""

import tempfile
import unittest
from pathlib import Path

import html_link_check


class CheckTest(unittest.TestCase):
    def setUp(self) -> None:
        directory = tempfile.TemporaryDirectory()
        self.addCleanup(directory.cleanup)
        self.root = Path(directory.name) / "html"
        for page in ["html/sub/index.html", "html/empty/image.png", "outside.html"]:
            path = Path(directory.name) / page
            path.parent.mkdir(parents=True, exist_ok=True)
            path.touch()

    def _errors(self, link: str) -> list[str]:
        (self.root / "index.html").write_text(f'<a href="{link}">x</a>', encoding="utf-8")
        return html_link_check.check(self.root, [])[1]

    def test_accepts_links_below_the_root(self) -> None:
        for link in ["sub/index.html", "sub/", "sub", "empty/image.png", "sub/../index.html#top"]:
            with self.subTest(link=link):
                self.assertEqual(self._errors(link), [])

    def test_rejects_a_missing_file(self) -> None:
        self.assertEqual(self._errors("missing.html"), ["index.html: missing.html"])

    def test_rejects_an_existing_file_outside_the_root(self) -> None:
        self.assertEqual(self._errors("../outside.html"), ["index.html: ../outside.html"])

    def test_rejects_a_directory_without_index(self) -> None:
        self.assertEqual(self._errors("empty/"), ["index.html: empty/"])


if __name__ == "__main__":
    unittest.main()
