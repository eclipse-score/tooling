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
"""S-CORE look of the HTML documentation, based on pydata-sphinx-theme.

List ``score_theme`` in ``extensions``. Values set in conf.py or with ``-D``
take precedence. ``sphinx_module`` sets the defaults of ``score_rules_score_revision``
(footer), ``score_repository_url`` (GitHub icon), ``score_logo`` and
``score_logo_dark`` in the environment. ``-Dhtml_theme=sphinx_rtd_theme`` selects the Read the Docs
theme: it keeps Sphinx's search and gets only the navigation defaults and the
diagram viewer. Any other ``html_theme`` disables the styling.

Search uses Pagefind instead of Sphinx's ``searchindex.js``; the index is
built after the HTML build (see ``sphinx_html_merge``). Further Pagefind
sites, relative to the site root, are searched with them when listed in
``score_search_merge_indexes``.
"""

import os
from pathlib import Path
from typing import Any

from sphinx.application import Sphinx
from sphinx.builders.html import StandaloneHTMLBuilder
from sphinx.config import Config

from score_theme.needs_layouts import DEFAULT_LAYOUT, NEEDS_LAYOUTS

HTML_THEME = "pydata_sphinx_theme"
RTD_THEME = "sphinx_rtd_theme"
ASSETS = Path(__file__).parent / "assets"
LOGOS = Path(__file__).parent / "logos"
CSS_FILES = (
    "css/score.css",
    "css/score_needs.css",
    "css/score_design.css",
    "css/score_lobster.css",
    "css/score_search.css",
)
TEMPLATES = Path(__file__).parent / "templates"
SEARCH_JS = "js/score_search.js"
VERSION_JS = "js/score_version.js"
PLANTUML_CSS = "css/score_plantuml.css"
PLANTUML_JS = "js/score_plantuml.js"
GITHUB_URL = "https://github.com/eclipse-score"
RULES_SCORE_URL = "https://github.com/eclipse-score/tooling/tree/main/bazel/rules/rules_score"

# sphinx-needs globs these, so their registration order depends on the filesystem:
# https://github.com/useblocks/sphinx-needs/issues/1913
_NEEDS_CSS_ORDER = {
    f"sphinx-needs/common_css/{name}.css": position
    for position, name in enumerate(("needstable", "need_core", "need_style", "need_toggle", "need_links"))
}


# Generated pages nest deeply and must stay reachable from the sidebar.
RTD_OPTIONS = {"collapse_navigation": False, "navigation_depth": -1}


def theme_options(github_url: str = GITHUB_URL) -> dict[str, Any]:
    """Default ``html_theme_options``."""
    return {
        "navbar_align": "content",
        "navbar_end": ["theme-switcher", "navbar-icon-links"],
        # Pagefind replaces the search of the theme.
        "disable_search": True,
        "navbar_persistent": ["pagefind-search"],
        "header_links_before_dropdown": 5,
        # The theme's default without "sourcelink".
        "secondary_sidebar_items": ["page-toc", "edit-this-page"],
        "icon_links": [
            {
                "name": "GitHub",
                "url": github_url,
                "icon": "fa-brands fa-github",
                "type": "fontawesome",
            }
        ],
        **RTD_OPTIONS,
        "logo": {
            "image_light": str(LOGOS / "Eclipse-S-CORE-colour-horizontal.png"),
            "image_dark": str(LOGOS / "Eclipse-S-CORE-dark.png"),
            "alt_text": "Eclipse S-CORE documentation - Home",
        },
    }


def _set_default(config: Config, name: str, value: Any) -> None:
    if name not in config._raw_config and name not in config.overrides:  # noqa: SLF001  no public API for "set by conf.py"
        setattr(config, name, value)


def _apply_pydata(app: Sphinx, config: Config) -> None:
    options = dict(config.html_theme_options)
    github_url = config.score_repository_url or GITHUB_URL
    if "icon_links" not in options:
        # Consumed here, as pydata would add a second icon for it.
        github_url = options.pop("github_url", None) or github_url
    defaults = theme_options(github_url)
    if config.score_rules_score_revision and "footer_center" not in options:
        defaults["footer_center"] = ["score-generated-with"]
        config.html_context = {
            **config.html_context,
            "score_rules_score_url": RULES_SCORE_URL,
            "score_rules_score_revision": config.score_rules_score_revision,
        }
    if config.score_version_switcher and "switcher" not in options:
        defaults["navbar_end"] = ["version-switcher", *defaults["navbar_end"]]
        defaults["switcher"] = {"json_url": "", "version_match": ""}
        defaults["check_switcher"] = False
        app.add_js_file(VERSION_JS, priority=500, defer="defer")
    if config.score_edit_links:
        defaults["use_edit_page_button"] = True
    if config.score_logo:
        defaults["logo"] = {
            "image_light": os.path.abspath(config.score_logo),
            "image_dark": os.path.abspath(config.score_logo_dark or config.score_logo),
            "alt_text": "Documentation - Home",
        }
    if isinstance(options.get("logo"), dict):
        options["logo"] = {**defaults["logo"], **options["logo"]}
    config.html_theme_options = {**defaults, **options}
    # Appended, so that conf.py templates take precedence.
    config.templates_path = [*config.templates_path, str(TEMPLATES)]
    for css_file in CSS_FILES:
        app.add_css_file(css_file, priority=500)
    merge_indexes = ",".join(path.strip() for path in config.score_search_merge_indexes if path.strip())
    app.add_js_file(SEARCH_JS, priority=500, defer="defer", **{"data-merge-indexes": merge_indexes})

    if "sphinx_needs" in app.extensions:
        config.needs_layouts = {**NEEDS_LAYOUTS, **config.needs_layouts}
        _set_default(config, "needs_default_layout", DEFAULT_LAYOUT)


def apply_defaults(app: Sphinx, config: Config) -> None:
    """Select the theme and fill in everything conf.py leaves unset."""
    _set_default(config, "html_theme", HTML_THEME)
    if config.html_theme not in (HTML_THEME, RTD_THEME):
        return

    # Prepended, so that a conf.py static path can replace individual files.
    config.html_static_path = [str(ASSETS), *config.html_static_path]
    if config.html_theme == HTML_THEME:
        _apply_pydata(app, config)
    else:
        config.html_theme_options = {**RTD_OPTIONS, **config.html_theme_options}
    if "sphinxcontrib.plantuml" in app.extensions:
        app.add_css_file(PLANTUML_CSS, priority=500)
        app.add_js_file(PLANTUML_JS, priority=500, loading_method="defer")


def disable_sphinx_search(app: Sphinx) -> None:
    """Skip ``searchindex.js`` and ``search.html``; Pagefind indexes the HTML output."""
    if app.config.html_theme == HTML_THEME and isinstance(app.builder, StandaloneHTMLBuilder):
        app.builder.search = False


def _needs_css_position(css_file: Any) -> int | None:
    filename = os.fspath(getattr(css_file, "filename", css_file))
    return _NEEDS_CSS_ORDER.get(Path(filename).as_posix().removeprefix("_static/"))


def order_needs_css(_app: Sphinx, _pagename: str, _templatename: str, context: dict[str, Any], _doctree: Any) -> None:
    """Sort the sphinx-needs stylesheets within the slots they occupy.

    Remove with sphinx-needs >= 9 (useblocks/sphinx-needs#1914).
    """
    css_files = context.get("css_files")
    if not isinstance(css_files, list):
        return
    positions = {
        i: position for i, css_file in enumerate(css_files) if (position := _needs_css_position(css_file)) is not None
    }
    slots = list(positions)
    result = list(css_files)
    for i, j in zip(slots, sorted(slots, key=positions.__getitem__), strict=True):
        result[i] = css_files[j]
    context["css_files"] = result


def check_edit_source(app: Sphinx, pagename: str, _template: str, context: dict[str, Any], _doctree: Any) -> None:
    """Show edit links only for pages that are symlinks to original sources.

    Sources staged by `sphinx_module` are symlinks to the checked-in files, so the
    symlink target decides whether a page is original or generated. Without symlinked
    sources (copy staging) the origin is unknown and edit links are hidden.
    """
    if not app.config.score_edit_links or app.config.html_theme != HTML_THEME:
        return
    root_doc = app.config.root_doc
    if pagename not in app.env.found_docs or not Path(app.env.doc2path(root_doc)).is_symlink():
        context["theme_use_edit_page_button"] = False
        return
    root = Path(app.env.doc2path(root_doc)).resolve().parents[len(Path(root_doc).parts) - 1]
    source = Path(app.env.doc2path(pagename)).resolve()
    if source != root / f"{pagename}{source.suffix}":
        context["theme_use_edit_page_button"] = False


def setup(app: Sphinx) -> dict[str, Any]:
    """Register the S-CORE theme defaults, options and event handlers."""
    app.add_config_value("score_search_merge_indexes", [], "html", [list])
    app.add_config_value("score_version_switcher", False, "html", bool)
    app.add_config_value("score_edit_links", False, "html", bool)
    app.add_config_value("score_rules_score_revision", os.environ.get("SCORE_RULES_SCORE_REVISION", ""), "html", str)
    app.add_config_value("score_repository_url", os.environ.get("SCORE_REPOSITORY_URL", ""), "html", str)
    app.add_config_value("score_logo", os.environ.get("SCORE_LOGO", ""), "html", str)
    app.add_config_value("score_logo_dark", os.environ.get("SCORE_LOGO_DARK", ""), "html", str)
    app.connect("config-inited", apply_defaults)
    app.connect("builder-inited", disable_sphinx_search)
    app.connect("html-page-context", order_needs_css)
    app.connect("html-page-context", check_edit_source)
    return {"version": "1.0", "parallel_read_safe": True, "parallel_write_safe": True}
