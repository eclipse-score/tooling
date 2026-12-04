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
import tempfile
import unittest
from pathlib import Path
from types import SimpleNamespace
from unittest import mock

from sphinx.errors import ExtensionError
from sphinx_module_ext import enable_llms_txt, finish_llms_txt, init_external_needs


class TestEnableLlmsTxt(unittest.TestCase):
    """Tests for enable_llms_txt's "config-inited" listener."""

    @staticmethod
    def _enable(enabled: bool, raw_config: dict | None = None, overrides: dict | None = None) -> tuple:
        app = mock.Mock()
        config = SimpleNamespace(score_llms_txt=enabled, _raw_config=raw_config or {}, overrides=overrides or {})
        enable_llms_txt(app, config)
        return app, config

    def test_loads_plugin_with_relative_links(self) -> None:
        app, config = self._enable(True)

        app.setup_extension.assert_called_once_with("sphinx_llms_txt")
        self.assertFalse(config.llms_txt_uri_template.startswith(("/", "{base_url}")))

    def test_not_loaded_unless_requested(self) -> None:
        app, _ = self._enable(False)

        app.setup_extension.assert_not_called()

    def test_uri_template_of_conf_or_command_line_is_kept(self) -> None:
        for kwargs in ({"raw_config": {"llms_txt_uri_template": "x"}}, {"overrides": {"llms_txt_uri_template": "x"}}):
            _, config = self._enable(True, **kwargs)

            self.assertFalse(hasattr(config, "llms_txt_uri_template"))


class TestFinishLlmsTxt(unittest.TestCase):
    """Tests for finish_llms_txt's "build-finished" listener."""

    @staticmethod
    def _finish(outdir: str, loaded: bool = True, exception: Exception | None = None, builder: str = "html") -> None:
        app = SimpleNamespace(
            extensions={"sphinx_llms_txt": None} if loaded else {},
            builder=SimpleNamespace(name=builder),
            outdir=outdir,
        )
        finish_llms_txt(app, exception)

    def test_fails_without_llms_txt(self) -> None:
        with tempfile.TemporaryDirectory() as outdir, self.assertRaises(ExtensionError):
            self._finish(outdir)

    def test_image_links_made_relative(self) -> None:
        with tempfile.TemporaryDirectory() as outdir:
            (Path(outdir) / "llms.txt").write_text("", encoding="utf-8")
            full = Path(outdir) / "llms-full.txt"
            full.write_text(".. image:: /_images/a.png\n(/_images/b.png) see docs/_images/c.png\n", encoding="utf-8")

            self._finish(outdir)

            self.assertEqual(
                full.read_text(encoding="utf-8"),
                ".. image:: _images/a.png\n(_images/b.png) see docs/_images/c.png\n",
            )

    def test_skipped_without_plugin_or_after_failure(self) -> None:
        with tempfile.TemporaryDirectory() as outdir:
            self._finish(outdir, loaded=False)
            self._finish(outdir, exception=RuntimeError())
            self._finish(outdir, builder="needs")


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
