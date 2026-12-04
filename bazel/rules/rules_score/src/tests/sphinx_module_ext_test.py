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
"""Unit tests for sphinx_module_ext."""

import json
import os
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path
from types import SimpleNamespace
from unittest import mock

from docutils import nodes
from docutils.utils import new_document
from sphinx.errors import ExtensionError

from sphinx_module_ext import (
    check_llms_txt,
    check_pagefind_index,
    drop_markdown_comments,
    export_python_path,
    init_external_needs,
)


class TestCheckLlmsTxt(unittest.TestCase):
    """Tests for check_llms_txt's "build-finished" listener."""

    def _check(self, outdir: str, enabled: bool = True) -> None:
        app = SimpleNamespace(
            extensions={"sphinx_llm.txt": None},
            config=SimpleNamespace(llms_txt_enabled=enabled),
            builder=SimpleNamespace(name="html"),
            outdir=outdir,
        )
        check_llms_txt(app, None)

    def test_fails_without_llms_txt(self) -> None:
        with tempfile.TemporaryDirectory() as outdir:
            with self.assertRaises(ExtensionError):
                self._check(outdir)

    def test_passes_with_llms_txt(self) -> None:
        with tempfile.TemporaryDirectory() as outdir:
            (Path(outdir) / "llms.txt").write_text("", encoding="utf-8")

            self._check(outdir)

    def test_skips_when_disabled(self) -> None:
        with tempfile.TemporaryDirectory() as outdir:
            self._check(outdir, enabled=False)


class TestCheckPagefindIndex(unittest.TestCase):
    """Tests for check_pagefind_index's "build-finished" listener."""

    def _check(self, outdir: str) -> None:
        app = SimpleNamespace(
            extensions={"atsphinx.pagefind": None},
            config=SimpleNamespace(pagefind_directory="_pagefind"),
            outdir=outdir,
        )
        check_pagefind_index(app, None)

    def test_fails_without_index(self) -> None:
        with tempfile.TemporaryDirectory() as outdir:
            with self.assertRaises(ExtensionError):
                self._check(outdir)

    def test_passes_with_index(self) -> None:
        with tempfile.TemporaryDirectory() as outdir:
            (Path(outdir) / "_pagefind").mkdir()
            (Path(outdir) / "_pagefind" / "pagefind-entry.json").write_text("{}", encoding="utf-8")

            self._check(outdir)


class TestExportPythonPath(unittest.TestCase):
    """Tests for export_python_path's "config-inited" listener."""

    @staticmethod
    def _export(enabled: bool) -> None:
        app = SimpleNamespace(extensions={"sphinx_llm.txt": None})
        export_python_path(app, SimpleNamespace(llms_txt_enabled=enabled))

    def test_child_interpreter_finds_packages_of_the_parent(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            (Path(tmp) / "only_on_parent_path.py").write_text("", encoding="utf-8")
            with mock.patch.dict(os.environ), mock.patch.object(sys, "path", [*sys.path, tmp]):
                self._export(enabled=True)

                subprocess.run([sys.executable, "-c", "import only_on_parent_path"], check=True)

    def test_environment_untouched_without_markdown_export(self) -> None:
        with mock.patch.dict(os.environ, {"PYTHONPATH": "unchanged"}):
            self._export(enabled=False)

            self.assertEqual(os.environ["PYTHONPATH"], "unchanged")


class TestDropMarkdownComments(unittest.TestCase):
    """Tests for drop_markdown_comments's "doctree-resolved" listener."""

    def _comments_left(self, builder_format: str) -> int:
        doctree = new_document("index")
        doctree += nodes.comment("", "# license")
        app = SimpleNamespace(builder=SimpleNamespace(format=builder_format))

        drop_markdown_comments(app, doctree, "index")

        return len(list(doctree.findall(nodes.comment)))

    def test_removed_from_markdown_only(self) -> None:
        self.assertEqual(self._comments_left("markdown"), 0)
        self.assertEqual(self._comments_left("html"), 1)


class TestInitExternalNeeds(unittest.TestCase):
    """Tests for init_external_needs's "config-inited" listener."""

    def test_uses_app_confdir_not_cwd(self) -> None:
        """Regression test: init_external_needs is invoked by Sphinx after its
        own chdir(confdir) (scoped to evaluating conf.py) has already been
        undone, so it must resolve needs_external_needs.json via app.confdir
        rather than the process's current working directory."""
        with tempfile.TemporaryDirectory() as tmp:
            confdir = Path(tmp) / "confdir"
            confdir.mkdir()
            (confdir / "needs_external_needs.json").write_text(
                json.dumps({"dep": {"json_path": "x", "version": "1.0"}}),
                encoding="utf-8",
            )
            elsewhere = Path(tmp) / "elsewhere"
            elsewhere.mkdir()
            old_cwd = Path.cwd()
            os.chdir(elsewhere)
            try:
                app = SimpleNamespace(confdir=str(confdir))
                config = SimpleNamespace()

                init_external_needs(app, config)
            finally:
                os.chdir(old_cwd)

            self.assertEqual(len(config.needs_external_needs), 1)
