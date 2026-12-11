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
import re
import tempfile
import unittest
from pathlib import Path
from types import SimpleNamespace
from typing import Any
from unittest import mock

import pydata_sphinx_theme
import score_theme
from sphinx.application import Sphinx
from sphinx.util.docutils import docutils_namespace


class TestScoreTheme(unittest.TestCase):
    def _build(
        self, conf: str = "", overrides: dict[str, Any] | None = None, builder: str = "html"
    ) -> tuple[Sphinx, Path]:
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
                builder,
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

    def test_plantuml_viewer(self) -> None:
        _, output = self._build('extensions.append("sphinxcontrib.plantuml")\n')

        index = (output / "index.html").read_text(encoding="utf-8")
        for asset in (score_theme.PLANTUML_CSS, score_theme.PLANTUML_JS):
            self.assertIn(asset, index)
            self.assertTrue((output / "_static" / asset).is_file())

    def test_no_plantuml_viewer_without_plantuml(self) -> None:
        _, output = self._build()

        index = (output / "index.html").read_text(encoding="utf-8")
        self.assertNotIn(score_theme.PLANTUML_CSS, index)
        self.assertNotIn(score_theme.PLANTUML_JS, index)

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

    def test_rtd_theme_keeps_sphinx_search_and_gets_the_viewer(self) -> None:
        app, output = self._build('extensions.append("sphinxcontrib.plantuml")\n', {"html_theme": "sphinx_rtd_theme"})

        self.assertEqual(app.config.html_theme_options["navigation_depth"], -1)
        self.assertFalse(app.config.html_theme_options["collapse_navigation"])
        index = (output / "index.html").read_text(encoding="utf-8")
        self.assertIn(score_theme.PLANTUML_JS, index)
        for absent in (score_theme.SEARCH_JS, "pagefind", "css/score.css", "data-pagefind-body"):
            self.assertNotIn(absent, index)
        self.assertTrue((output / "searchindex.js").is_file())
        self.assertTrue((output / "search.html").is_file())

    def test_github_icon_links_to_github_url(self) -> None:
        repository = "https://github.com/eclipse-score/tooling"

        _, output = self._build(overrides={"html_theme_options.github_url": repository})

        index = (output / "index.html").read_text(encoding="utf-8")
        self.assertIn(f'href="{repository}"', index)
        self.assertNotIn(f'href="{score_theme.GITHUB_URL}"', index)

    def test_github_icon_links_to_repository(self) -> None:
        repository = "https://github.com/eclipse-score/tooling"

        _, output = self._build(overrides={"score_repository_url": repository})

        self.assertIn(f'href="{repository}"', (output / "index.html").read_text(encoding="utf-8"))

    def test_github_url_overrides_repository(self) -> None:
        _, output = self._build(
            overrides={
                "score_repository_url": "https://example.test/detected",
                "html_theme_options.github_url": "https://example.test/chosen",
            }
        )

        index = (output / "index.html").read_text(encoding="utf-8")
        self.assertIn('href="https://example.test/chosen"', index)
        self.assertNotIn("https://example.test/detected", index)

    def test_logo_replaces_score_logo(self) -> None:
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        logo = Path(tmp.name) / "company.svg"
        logo.write_text('<svg xmlns="http://www.w3.org/2000/svg"/>', encoding="utf-8")

        _, output = self._build(overrides={"score_logo": str(logo)})

        index = (output / "index.html").read_text(encoding="utf-8")
        self.assertIn("_static/company.svg", index)
        self.assertNotIn("Eclipse-S-CORE", index)

    def test_footer_names_generator(self) -> None:
        _, output = self._build(overrides={"score_rules_score_revision": "version 1.2.3"})

        index = (output / "index.html").read_text(encoding="utf-8")
        self.assertIn(f'Generated with <a href="{score_theme.RULES_SCORE_URL}">rules_score</a> version 1.2.3.', index)

    def test_no_footer_without_generator(self) -> None:
        _, output = self._build()

        self.assertNotIn("Generated with", (output / "index.html").read_text(encoding="utf-8"))

    def test_pagefind_replaces_sphinx_search(self) -> None:
        _, output = self._build()

        index = (output / "index.html").read_text(encoding="utf-8")
        self.assertIn("<pagefind-modal-trigger>", index)
        self.assertIn('data-merge-indexes=""', index)
        self.assertIn(score_theme.SEARCH_JS, index)
        self.assertTrue((output / "_static" / score_theme.SEARCH_JS).is_file())
        self.assertIn("<div data-pagefind-body>", index)
        for absent in ("pst-search-dialog", "searchindex.js", "searchtools.js"):
            self.assertNotIn(absent, index)
        self.assertFalse((output / "searchindex.js").exists())
        self.assertFalse((output / "search.html").exists())

    def test_dirhtml_builder_also_replaces_sphinx_search(self) -> None:
        _, output = self._build(builder="dirhtml")

        self.assertTrue((output / "index.html").is_file())
        self.assertFalse((output / "searchindex.js").exists())
        self.assertFalse((output / "search" / "index.html").exists())

    def test_non_html_builder_is_left_alone(self) -> None:
        app, output = self._build(builder="text")

        self.assertFalse(hasattr(app.builder, "search"))
        self.assertTrue((output / "index.txt").is_file())

    def test_general_index_is_not_searchable(self) -> None:
        _, output = self._build()

        self.assertIn("<div data-pagefind-body>", (output / "index.html").read_text(encoding="utf-8"))
        self.assertNotIn("data-pagefind-body", (output / "genindex.html").read_text(encoding="utf-8"))

    def test_merge_indexes_are_passed_to_the_search(self) -> None:
        _, output = self._build(overrides={"score_search_merge_indexes": "examples/a, examples/b/"})

        index = (output / "index.html").read_text(encoding="utf-8")
        self.assertIn('data-merge-indexes="examples/a,examples/b/"', index)

    def test_version_switcher_is_opt_in(self) -> None:
        _, default = self._build()
        _, enabled = self._build(overrides={"score_version_switcher": True})

        self.assertNotIn(score_theme.VERSION_JS, (default / "index.html").read_text(encoding="utf-8"))
        index = (enabled / "index.html").read_text(encoding="utf-8")
        self.assertIn("version-switcher__button", index)
        self.assertIn(score_theme.VERSION_JS, index)
        self.assertTrue((enabled / "_static" / score_theme.VERSION_JS).is_file())

    def test_explicit_version_switcher_takes_precedence(self) -> None:
        conf = (
            'html_theme_options = {"switcher": {"json_url": "https://example.test/versions.json", '
            '"version_match": "v1"}, "check_switcher": False}\n'
        )
        app, output = self._build(conf, overrides={"score_version_switcher": True})

        self.assertEqual(app.config.html_theme_options["switcher"]["version_match"], "v1")
        self.assertNotIn(score_theme.VERSION_JS, (output / "index.html").read_text(encoding="utf-8"))

    def test_layout_matches_extrahead_of_pydata(self) -> None:
        # Our layout.html copies this block without the search scripts.
        block = re.compile(r"\{%- block extrahead %\}.*?\{%- endblock extrahead %\}", re.DOTALL)
        search_scripts = re.compile(r"\s*\{% if pagename == 'search' %\}.*?\{% endif %\}", re.DOTALL)
        pydata = Path(pydata_sphinx_theme.__file__).parent / "theme" / "pydata_sphinx_theme" / "layout.html"
        ours = Path(score_theme.TEMPLATES) / "layout.html"

        pydata_block = block.search(pydata.read_text(encoding="utf-8"))
        our_block = block.search(ours.read_text(encoding="utf-8"))
        assert pydata_block is not None, f"extrahead block not found in {pydata}"
        assert our_block is not None, f"extrahead block not found in {ours}"
        expected = search_scripts.sub("", pydata_block.group())

        self.assertEqual(our_block.group(), expected)

    def test_theme_override_on_command_line(self) -> None:
        app, _ = self._build(overrides={"html_theme": "alabaster"})

        self.assertEqual(app.config.html_theme, "alabaster")

    def _build_staged(self, *, symlinked: bool) -> Path:
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        root = Path(tmp.name)
        original, staged = root / "original", root / "staged"
        original.mkdir()
        staged.mkdir()
        (original / "index.rst").write_text("Title\n=====\n\n.. toctree::\n\n   page\n   generated\n", encoding="utf-8")
        (original / "page.rst").write_text("Page\n====\n", encoding="utf-8")
        (staged / "generated.rst").write_text("Generated\n=========\n", encoding="utf-8")
        (staged / "conf.py").write_text('extensions = ["sphinx_needs", "score_theme"]\n', encoding="utf-8")
        for name in ("index.rst", "page.rst"):
            if symlinked:
                (staged / name).symlink_to(original / name)
            else:
                (staged / name).write_text((original / name).read_text(encoding="utf-8"), encoding="utf-8")
        output = root / "html"
        with docutils_namespace():
            Sphinx(
                staged,
                staged,
                output,
                root / "doctrees",
                "html",
                confoverrides={
                    "score_edit_links": True,
                    "html_context.github_user": "eclipse-score",
                    "html_context.github_repo": "tooling",
                    "html_context.github_version": "main",
                    "html_context.doc_path": "docs",
                },
                status=None,
                warning=io.StringIO(),
            ).build()
        return output

    def test_edit_links_skip_generated_pages(self) -> None:
        output = self._build_staged(symlinked=True)

        edit_url = "https://github.com/eclipse-score/tooling/edit/main/docs/"
        self.assertIn(f"{edit_url}page.rst", (output / "page.html").read_text(encoding="utf-8"))
        self.assertNotIn(edit_url, (output / "generated.html").read_text(encoding="utf-8"))

    def test_edit_links_are_hidden_without_symlinked_sources(self) -> None:
        output = self._build_staged(symlinked=False)

        for page in ("index", "page", "generated"):
            self.assertNotIn("/edit/main/", (output / f"{page}.html").read_text(encoding="utf-8"))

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

        score_theme.order_needs_css(mock.Mock(spec=Sphinx), "index", "page.html", context, None)

        self.assertEqual(context["css_files"], ["first.css", table, "middle.css", links])


if __name__ == "__main__":
    unittest.main()
