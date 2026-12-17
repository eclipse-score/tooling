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

import gc
import json
import os
import tempfile
import unittest
from pathlib import Path
from types import SimpleNamespace
from unittest import mock

from docutils import nodes
from docutils.utils import new_document
from plantuml_lexer import PlantUmlLexer
from pygments.token import Comment, Error, Keyword, Name, Number, Operator
from sphinx.application import Sphinx
from sphinx.errors import ExtensionError
from sphinx.util.docutils import docutils_namespace
from sphinx_module_ext import (
    enable_bzl_domain,
    enable_llms_txt,
    finish_llms_txt,
    freeze_gc_before_read,
    freeze_gc_before_write,
    highlight_plantuml_includes,
    init_external_needs,
    insert_maturity_stamp,
    restore_gc,
    setup,
    tune_gc,
)
from trlc_lexer import TrlcLexer


class TestEnableBzlDomain(unittest.TestCase):
    def test_opt_in_preserves_existing_myst_extensions(self) -> None:
        app = mock.Mock(extensions={"myst_parser": None})
        original = ["colon_fence", "fieldlist"]
        config = SimpleNamespace(score_bzl_domain=True, myst_enable_extensions=original)

        enable_bzl_domain(app, config)

        app.setup_extension.assert_called_once_with("sphinx_bzl.bzl")
        self.assertEqual(config.myst_enable_extensions, ["colon_fence", "fieldlist", "deflist"])
        self.assertEqual(original, ["colon_fence", "fieldlist"])

    def test_off_does_not_change_consumer_configuration(self) -> None:
        app = mock.Mock(extensions={})
        config = SimpleNamespace(score_bzl_domain=False)

        enable_bzl_domain(app, config)

        app.setup_extension.assert_not_called()
        self.assertFalse(hasattr(config, "myst_enable_extensions"))

    def test_requires_myst_when_enabled(self) -> None:
        app = mock.Mock(extensions={})
        config = SimpleNamespace(score_bzl_domain=True)

        with self.assertRaisesRegex(ExtensionError, "requires myst_parser"):
            enable_bzl_domain(app, config)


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


class TestTrlcLexer(unittest.TestCase):
    SOURCE = """package Demo
import ScoreReq

/* header */
ScoreReq.CompReq COMP_001 {
    description = "text"
    safety = ScoreReq.Asil.B
    derived_from = [Demo.FEAT_001@1]
    version = 1
}
"""

    def _tokens(self) -> list:
        return [(t, v) for t, v in TrlcLexer().get_tokens(self.SOURCE) if v.strip()]

    def test_no_error_tokens(self) -> None:
        self.assertFalse([v for t, v in self._tokens() if t is Error])

    def test_record_reference_and_keywords(self) -> None:
        tokens = self._tokens()
        self.assertIn((Keyword.Namespace, "package"), tokens)
        self.assertIn((Name.Class, "ScoreReq.CompReq"), tokens)
        self.assertIn((Name.Variable, "COMP_001"), tokens)
        self.assertIn((Name.Attribute, "derived_from"), tokens)
        self.assertIn((Name.Constant, "FEAT_001"), tokens)
        self.assertIn((Number.Integer, "1"), tokens)

    def test_registered_by_extension(self) -> None:
        app = mock.Mock()

        setup(app)

        app.add_lexer.assert_any_call("trlc", TrlcLexer)


class TestTrlcLexerSections(unittest.TestCase):
    def test_record_inside_section_is_highlighted(self) -> None:
        source = 'section "Group" {\n    ScoreReq.CompReq COMP_002 {\n        version = 1\n    }\n}\n'

        tokens = [(t, v) for t, v in TrlcLexer().get_tokens(source) if v.strip()]

        self.assertIn((Name.Class, "ScoreReq.CompReq"), tokens)
        self.assertIn((Name.Variable, "COMP_002"), tokens)
        self.assertFalse([v for t, v in tokens if t is Error])


class TestPlantUmlLexer(unittest.TestCase):
    SOURCE = """@startuml
' comment
namespace demo {
    class Bar <<final>> {
        - foo_ : int* const
        + Run(x: int) const : bool
    }
}
Bar *-- Foo : owns
Controller -> Bar : Run(x)
@enduml
"""

    def _tokens(self) -> list:
        return [(t, v) for t, v in PlantUmlLexer().get_tokens(self.SOURCE) if v.strip()]

    def test_no_error_tokens(self) -> None:
        self.assertFalse([v for t, v in self._tokens() if t is Error])

    def test_declarations_members_and_arrows(self) -> None:
        tokens = self._tokens()
        self.assertIn((Comment.Single, "' comment"), tokens)
        self.assertIn((Keyword.Declaration, "namespace"), tokens)
        self.assertIn((Keyword.Declaration, "class"), tokens)
        self.assertIn((Name.Decorator, "final"), tokens)
        self.assertIn((Keyword.Type, "-"), tokens)
        self.assertIn((Name.Function, "Run"), tokens)
        self.assertIn((Operator, "*--"), tokens)
        self.assertIn((Operator, "->"), tokens)

    def test_included_puml_files_use_plantuml_lexer(self) -> None:
        explicit = nodes.literal_block("x", "x", source="a.puml", language="text")
        other = nodes.literal_block("x", "x", source="a.cpp", language="text")
        doctree = new_document("<test>")
        doctree += [explicit, other]

        highlight_plantuml_includes(mock.Mock(), doctree)

        self.assertEqual(explicit["language"], "plantuml")
        self.assertEqual(other["language"], "text")

    def test_registered_by_extension(self) -> None:
        app = mock.Mock()

        setup(app)

        app.add_lexer.assert_any_call("plantuml", PlantUmlLexer)
        app.add_lexer.assert_any_call("puml", PlantUmlLexer)

    def test_gc_listeners_registered_by_extension(self) -> None:
        app = mock.Mock()

        setup(app)

        app.connect.assert_any_call("builder-inited", tune_gc)
        app.connect.assert_any_call("env-before-read-docs", freeze_gc_before_read)
        app.connect.assert_any_call("write-started", freeze_gc_before_write)
        app.connect.assert_any_call("build-finished", restore_gc)


class TestInsertMaturityStamp(unittest.TestCase):
    """Tests for insert_maturity_stamp's "doctree-read" listener, in a Sphinx build."""

    _LICENSE = "..\n   # License header\n\n"

    def _stamps(self, pages: dict[str, str]) -> dict[str, list[tuple[int, list[str], str]]]:
        """Returns the stamps of each page: index in its first section, classes and text."""
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        root = Path(tmp.name)
        for name, content in pages.items():
            (root / name).write_text(content, encoding="utf-8")
        (root / "conf.py").write_text("", encoding="utf-8")
        with docutils_namespace():
            app = Sphinx(root, root, root / "out", root / "doctrees", "dummy", status=None, warning=None)
            app.connect("doctree-read", insert_maturity_stamp, priority=900)
            app.build()
            stamps = {}
            for docname in app.env.found_docs:
                section = next(app.env.get_doctree(docname).findall(nodes.section), None)
                stamps[docname] = [
                    (index, node["classes"], node.astext())
                    for index, node in enumerate(section or [])
                    if isinstance(node, nodes.paragraph) and "score-stamp" in node["classes"]
                ]
        return stamps

    def test_stamp_follows_the_title(self) -> None:
        stamps = self._stamps(
            {
                "index.rst": ":score-maturity: release\n\nTitle\n=====\n\nBody\n",
                "other.rst": ":score-maturity: development\n\nOther\n=====\n",
            }
        )

        self.assertEqual(stamps["index"], [(1, ["score-stamp", "score-stamp-release"], "Maturity: release")])
        self.assertEqual(stamps["other"], [(1, ["score-stamp", "score-stamp-development"], "Maturity: development")])

    def test_metadata_after_a_comment(self) -> None:
        stamps = self._stamps({"index.rst": self._LICENSE + ":score-maturity: release\n\nTitle\n=====\n"})

        self.assertEqual([stamp[2] for stamp in stamps["index"]], ["Maturity: release"])

    def test_title_of_an_included_file(self) -> None:
        stamps = self._stamps(
            {
                "index.rst": ":score-maturity: release\n\n.. include:: index.rst.inc\n",
                "index.rst.inc": self._LICENSE + "Title\n=====\n\nBody\n",
            }
        )

        self.assertEqual([stamp[2] for stamp in stamps["index"]], ["Maturity: release"])

    def test_no_stamp_without_metadata(self) -> None:
        stamps = self._stamps({"index.rst": "Title\n=====\n"})

        self.assertEqual(stamps["index"], [])


class TestGcTuning(unittest.TestCase):
    def setUp(self) -> None:
        saved = gc.get_threshold()
        self.addCleanup(lambda: gc.set_threshold(*saved))
        self.addCleanup(gc.unfreeze)

    def test_build_raises_thresholds_and_freezes_then_restores(self) -> None:
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        root = Path(tmp.name)
        (root / "index.rst").write_text("Title\n=====\n", encoding="utf-8")
        (root / "conf.py").write_text("", encoding="utf-8")
        before = gc.get_threshold()
        seen = {}

        with docutils_namespace():
            app = Sphinx(root, root, root / "out", root / "doctrees", "dummy", status=None, warning=None)
            tune_gc(app)  # builder-inited already fired inside the constructor
            app.connect("env-before-read-docs", freeze_gc_before_read)
            app.connect("write-started", freeze_gc_before_write)
            app.connect("build-finished", restore_gc)
            app.connect(
                "write-started",
                lambda *_: seen.update(threshold=gc.get_threshold(), frozen=gc.get_freeze_count()),
                priority=999,
            )
            app.build()

        self.assertEqual(seen["threshold"], (100_000, 50, 100))
        self.assertGreater(seen["frozen"], 0)
        self.assertEqual(gc.get_threshold(), before)
        self.assertEqual(gc.get_freeze_count(), 0)
