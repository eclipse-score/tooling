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
from typing import Any, Dict, Iterable
from unittest import mock

from python.runfiles import runfiles
from sphinx.util.tags import Tags

_OPTIONAL = ["score_theme", "atsphinx.pagefind", "sphinx_llm.txt"]


def _helpers_stub() -> ModuleType:
    stub = ModuleType("sphinx_conf_helpers")
    stub.DEFAULT_MYST_ENABLE_EXTENSIONS = []
    stub.DEFAULT_EXCLUDE_PATTERNS = []
    stub.suppress_warnings_for_builder = lambda _builder: []
    stub.load_metamodel_needs_schema = lambda: {
        "needs_types": [],
        "needs_extra_options": [],
        "needs_extra_links": [],
        "needs_id_regex": "",
    }
    return stub


def _load_conf(builder: str, missing: Iterable[str] = (), tags: Iterable[str] = ()) -> Dict[str, Any]:
    path = runfiles.Create().Rlocation(os.environ["CONF_TEMPLATE"])
    source = Path(path).read_text(encoding="utf-8").replace("{BUILDER}", builder)
    real_find_spec = importlib.util.find_spec

    def find_spec(name: str, *args: Any) -> Any:
        if name in missing:
            raise ModuleNotFoundError(name)
        if name in _OPTIONAL:
            return object()
        return real_find_spec(name, *args)

    namespace: Dict[str, Any] = {"__name__": "conf", "tags": Tags(list(tags))}
    with (
        mock.patch.dict(sys.modules, {"sphinx_conf_helpers": _helpers_stub()}),
        mock.patch("importlib.util.find_spec", find_spec),
    ):
        exec(compile(source, path, "exec"), namespace)
    return namespace


class TestConfTemplateExtensions(unittest.TestCase):
    def test_html_loads_all_optional_extensions(self) -> None:
        namespace = _load_conf("html")
        extensions = namespace["extensions"]

        for name in _OPTIONAL:
            self.assertIn(name, extensions)
        self.assertFalse(namespace["llms_txt_enabled"])

    def test_markdown_sub_build_skips_search(self) -> None:
        extensions = _load_conf("html", tags=["sphinx_llm_markdown"])["extensions"]

        self.assertIn("sphinx_llm.txt", extensions)
        self.assertNotIn("atsphinx.pagefind", extensions)

    def test_defines_own_extension_lists(self) -> None:
        namespace = _load_conf("html")

        for name in ("templates_path", "html_static_path"):
            self.assertEqual(namespace[name], [])

    def test_needs_pass_skips_search_and_llms(self) -> None:
        extensions = _load_conf("needs")["extensions"]

        self.assertIn("score_theme", extensions)
        self.assertNotIn("atsphinx.pagefind", extensions)
        self.assertNotIn("sphinx_llm.txt", extensions)

    def test_missing_packages_are_skipped(self) -> None:
        with self.assertLogs("sphinx.conf", level="WARNING") as logs:
            namespace = _load_conf("html", missing=_OPTIONAL)
        extensions = namespace["extensions"]

        for name in _OPTIONAL:
            self.assertNotIn(name, extensions)
            self.assertTrue(any(name in line for line in logs.output))
        self.assertIn("sphinx_needs", extensions)
        self.assertNotIn("llms_txt_enabled", namespace)


if __name__ == "__main__":
    unittest.main()
