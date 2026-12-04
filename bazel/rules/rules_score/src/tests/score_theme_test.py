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
"""Tests of the score_theme Sphinx extension, run against real HTML builds."""

import io
import tempfile
import unittest
from pathlib import Path
from types import SimpleNamespace
from typing import Any, Dict, Optional, Tuple

from sphinx.application import Sphinx
from sphinx.util.docutils import docutils_namespace

import score_theme


class TestScoreTheme(unittest.TestCase):
    def _build(self, conf: str = "", overrides: Optional[Dict[str, Any]] = None) -> Tuple[Sphinx, Path]:
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        root = Path(tmp.name)
        source = root / "source"
        source.mkdir()
        (source / "conf.py").write_text('extensions = ["sphinx_needs", "score_theme"]\n' + conf, encoding="utf-8")
        (source / "index.rst").write_text("Title\n=====\n", encoding="utf-8")
        output = root / "html"
        warnings = io.StringIO()
        with docutils_namespace():
            app = Sphinx(
                source,
                source,
                output,
                root / "doctrees",
                "html",
                confoverrides=overrides,
                status=None,
                warning=warnings,
            )
            app.build()
        self.assertNotIn("theme", warnings.getvalue())
        return app, output

    def test_defaults(self) -> None:
        app, output = self._build()

        self.assertEqual(app.config.html_theme, "pydata_sphinx_theme")
        self.assertEqual(app.config.needs_default_layout, "score")
        self.assertIn("score", app.config.needs_layouts)
        index = (output / "index.html").read_text(encoding="utf-8")
        self.assertNotIn("_sources/index.rst.txt", index)
        for css_file in score_theme.CSS_FILES:
            self.assertIn(css_file, index)
            self.assertTrue((output / "_static" / css_file).is_file())
        for logo in ("Eclipse-S-CORE-colour-horizontal.png", "Eclipse-S-CORE-dark.png"):
            self.assertEqual(list((output / "_static").rglob(logo)), [output / "_static" / logo])

    def test_conf_values_take_precedence(self) -> None:
        app, _ = self._build(
            'html_theme_options = {"navbar_align": "left"}\nneeds_default_layout = "clean"\n',
        )

        self.assertEqual(app.config.html_theme_options["navbar_align"], "left")
        self.assertEqual(app.config.html_theme_options["navigation_depth"], -1)
        self.assertEqual(app.config.needs_default_layout, "clean")

    def test_logo_of_conf_keeps_default_images(self) -> None:
        app, _ = self._build('html_theme_options = {"logo": {"text": "Module"}}\n')

        logo = app.config.html_theme_options["logo"]
        self.assertEqual(logo["text"], "Module")
        self.assertTrue(logo["image_light"].endswith("Eclipse-S-CORE-colour-horizontal.png"))

    def test_static_path_of_conf_replaces_a_stylesheet(self) -> None:
        with tempfile.TemporaryDirectory() as static:
            (Path(static) / "css").mkdir()
            (Path(static) / "css" / "score.css").write_text("/* replaced */", encoding="utf-8")

            _, output = self._build(f"html_static_path = [{static!r}]\n")

            self.assertEqual((output / "_static" / "css" / "score.css").read_text(encoding="utf-8"), "/* replaced */")

    def test_other_theme_in_conf_is_left_unstyled(self) -> None:
        _, output = self._build('html_theme = "alabaster"\n')

        self.assertNotIn("css/score.css", (output / "index.html").read_text(encoding="utf-8"))

    def test_github_icon_links_to_github_url(self) -> None:
        repository = "https://github.com/eclipse-score/tooling"

        _, output = self._build(overrides={"html_theme_options.github_url": repository})

        index = (output / "index.html").read_text(encoding="utf-8")
        self.assertIn(f'href="{repository}"', index)
        self.assertNotIn(f'href="{score_theme.GITHUB_URL}"', index)

    def test_pagefind_search(self) -> None:
        # atsphinx-pagefind mutates these lists, which would otherwise be Sphinx's shared defaults.
        _, output = self._build('extensions.append("atsphinx.pagefind")\ntemplates_path = []\nhtml_static_path = []\n')

        search = (output / "search.html").read_text(encoding="utf-8")
        self.assertIn('id="score-search"', search)
        self.assertNotIn("searchindex.js", search)
        index = (output / "index.html").read_text(encoding="utf-8")
        self.assertNotIn("searchindex.js", index)
        self.assertIn("<span data-pagefind-ignore>#</span>", index)
        self.assertIn('id="score-search-dialog"', index)
        self.assertIn('src="_pagefind/pagefind-ui.js"', index)
        self.assertEqual(search.count('src="_pagefind/pagefind-ui.js"'), 1)
        self.assertTrue((output / "_pagefind" / "pagefind-ui.js").is_file())
        self.assertTrue(list((output / "_pagefind" / "fragment").iterdir()), "no page was indexed")

    def test_search_template_of_conf_takes_precedence(self) -> None:
        with tempfile.TemporaryDirectory() as templates:
            (Path(templates) / "search.html").write_text("custom search", encoding="utf-8")

            _, output = self._build(
                f'extensions.append("atsphinx.pagefind")\ntemplates_path = [{templates!r}]\nhtml_static_path = []\n'
            )

            self.assertEqual((output / "search.html").read_text(encoding="utf-8"), "custom search")
            self.assertIn('id="score-search-dialog"', (output / "index.html").read_text(encoding="utf-8"))

    def test_theme_override_on_command_line(self) -> None:
        app, _ = self._build(overrides={"html_theme": "alabaster"})

        self.assertEqual(app.config.html_theme, "alabaster")

    def test_needs_css_is_ordered_within_its_slots(self) -> None:
        prefix = "_static/sphinx-needs/common_css/"
        context = {
            "css_files": [
                "first.css",
                SimpleNamespace(filename=prefix + "need_links.css"),
                "middle.css",
                prefix + "needstable.css",
            ]
        }
        links, table = context["css_files"][1], context["css_files"][3]

        score_theme.order_needs_css(None, "index", "page.html", context, None)

        self.assertEqual(context["css_files"], ["first.css", table, "middle.css", links])


if __name__ == "__main__":
    unittest.main()
