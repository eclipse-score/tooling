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
"""Tests of the extension selection in the default conf.py template."""

import importlib.util
import os
import sys
import unittest
from pathlib import Path
from types import ModuleType
from typing import Any
from unittest import mock

from python.runfiles import runfiles
from sphinx.util.tags import Tags

_THEME = "score_theme"


class _HelpersStub(ModuleType):
    def __init__(self) -> None:
        super().__init__("sphinx_conf_helpers")
        self.DEFAULT_MYST_ENABLE_EXTENSIONS: list[str] = []
        self.DEFAULT_EXCLUDE_PATTERNS: list[str] = []

    @staticmethod
    def suppress_warnings_for_builder(_builder: str) -> list[str]:
        return []

    @staticmethod
    def load_metamodel_needs_schema() -> dict[str, Any]:
        return {
            "needs_types": [],
            "needs_extra_options": [],
            "needs_extra_links": [],
            "needs_id_regex": "",
        }


def _load_conf(builder: str, theme_installed: bool = True) -> dict[str, Any]:
    files = runfiles.Create()
    if files is None:
        raise RuntimeError("Bazel runfiles are unavailable")
    path = files.Rlocation(os.environ["CONF_TEMPLATE"])
    if path is None:
        raise FileNotFoundError(f"Runfile not found: {os.environ['CONF_TEMPLATE']}")
    source = Path(path).read_text(encoding="utf-8").replace("{BUILDER}", builder)
    real_find_spec = importlib.util.find_spec

    def find_spec(name: str, *args: Any) -> Any:
        if name == _THEME:
            if not theme_installed:
                raise ModuleNotFoundError(name)
            return object()
        return real_find_spec(name, *args)

    namespace: dict[str, Any] = {"__name__": "conf", "tags": Tags()}
    with (
        mock.patch.dict(sys.modules, {"sphinx_conf_helpers": _HelpersStub()}),
        mock.patch("importlib.util.find_spec", find_spec),
    ):
        exec(compile(source, path, "exec"), namespace)
    return namespace


class TestConfTemplateExtensions(unittest.TestCase):
    def test_html_loads_score_theme(self) -> None:
        namespace = _load_conf("html")

        self.assertIn(_THEME, namespace["extensions"])
        self.assertNotIn("html_theme", namespace)

    def test_defines_own_extension_lists(self) -> None:
        namespace = _load_conf("html")

        for name in ("templates_path", "html_static_path"):
            self.assertEqual(namespace[name], [])

    def test_missing_score_theme_falls_back_to_rtd_theme(self) -> None:
        namespace = _load_conf("html", theme_installed=False)

        self.assertNotIn(_THEME, namespace["extensions"])
        self.assertIn("sphinx_needs", namespace["extensions"])
        self.assertEqual(namespace["html_theme"], "sphinx_rtd_theme")
        self.assertEqual(namespace["html_theme_options"], {"collapse_navigation": False, "navigation_depth": -1})


if __name__ == "__main__":
    unittest.main()
