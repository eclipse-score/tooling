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
take precedence. Selecting another ``html_theme`` disables the styling.
"""

import os
import sys
from pathlib import Path
from typing import Any, Dict

from sphinx.application import Sphinx
from sphinx.config import Config

from score_theme.needs_layouts import DEFAULT_LAYOUT, NEEDS_LAYOUTS

HTML_THEME = "pydata_sphinx_theme"
ASSETS = Path(__file__).parent / "assets"
LOGOS = Path(__file__).parent / "logos"
CSS_FILES = ("css/score.css", "css/score_needs.css", "css/score_design.css")
PAGEFIND_TEMPLATES = Path(__file__).parent / "templates" / "pagefind"
GITHUB_URL = "https://github.com/eclipse-score"

# sphinx-needs globs these, so their registration order depends on the filesystem:
# https://github.com/useblocks/sphinx-needs/issues/1913
_NEEDS_CSS_ORDER = {
    f"sphinx-needs/common_css/{name}.css": position
    for position, name in enumerate(("needstable", "need_core", "need_style", "need_toggle", "need_links"))
}


def theme_options(github_url: str = GITHUB_URL) -> Dict[str, Any]:
    """Default ``html_theme_options``."""
    return {
        "navbar_align": "content",
        "navbar_end": ["theme-switcher", "navbar-icon-links"],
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
        # Generated pages nest deeply and must stay reachable from the sidebar.
        "collapse_navigation": False,
        "navigation_depth": -1,
        "logo": {
            "image_light": str(LOGOS / "Eclipse-S-CORE-colour-horizontal.png"),
            "image_dark": str(LOGOS / "Eclipse-S-CORE-dark.png"),
            "alt_text": "Eclipse S-CORE documentation - Home",
        },
    }


def _set_default(config: Config, name: str, value: Any) -> None:
    # Sphinx has no public way to tell whether conf.py sets a value.
    if name not in config._raw_config and name not in config.overrides:
        setattr(config, name, value)


def apply_defaults(app: Sphinx, config: Config) -> None:
    """Select the theme and fill in everything conf.py leaves unset."""
    _set_default(config, "html_theme", HTML_THEME)
    if config.html_theme != HTML_THEME:
        return

    options = dict(config.html_theme_options)
    github_url = GITHUB_URL
    if "icon_links" not in options:
        # Consumed here, as pydata would add a second icon for it.
        github_url = options.pop("github_url", None) or GITHUB_URL
    defaults = theme_options(github_url)
    if isinstance(options.get("logo"), dict):
        options["logo"] = {**defaults["logo"], **options["logo"]}
    config.html_theme_options = {**defaults, **options}
    # Prepended, so that a conf.py static path can replace individual files.
    config.html_static_path = [str(ASSETS), *config.html_static_path]
    for css_file in CSS_FILES:
        app.add_css_file(css_file, priority=500)

    if "sphinx_needs" in app.extensions:
        config.needs_layouts = {**NEEDS_LAYOUTS, **config.needs_layouts}
        _set_default(config, "needs_default_layout", DEFAULT_LAYOUT)


def apply_search_defaults(app: Sphinx, config: Config) -> None:
    """Fit the search page of atsphinx-pagefind, if loaded, to the theme."""
    if "atsphinx.pagefind" not in app.extensions or config.html_theme != HTML_THEME:
        return

    _set_default(config, "pagefind_root_selector", "article.bd-article")
    # atsphinx-pagefind prepends its own; order: conf.py, ours, atsphinx-pagefind.
    pagefind_templates = str(Path(sys.modules["atsphinx.pagefind"].__file__).resolve().parent / "_templates")
    user_templates = [path for path in config.templates_path if path != pagefind_templates]
    config.templates_path = [*user_templates, str(PAGEFIND_TEMPLATES), pagefind_templates]
    app.add_css_file("css/score_search.css", priority=500)


def hide_headerlinks_from_search(app: Sphinx) -> None:
    """Keep the "#" of the heading links out of the Pagefind index."""
    if "atsphinx.pagefind" not in app.extensions or app.config.html_theme != HTML_THEME:
        return

    _set_default(app.config, "html_permalinks_icon", "<span data-pagefind-ignore>#</span>")


def _needs_css_position(css_file: Any) -> int | None:
    filename = os.fspath(getattr(css_file, "filename", css_file))
    return _NEEDS_CSS_ORDER.get(Path(filename).as_posix().removeprefix("_static/"))


def order_needs_css(_app: Sphinx, _pagename: str, _templatename: str, context: Dict[str, Any], _doctree: Any) -> None:
    """Sort the sphinx-needs stylesheets within the slots they occupy.

    Remove with sphinx-needs >= 9 (useblocks/sphinx-needs#1914).
    """
    css_files = context.get("css_files")
    if not isinstance(css_files, list):
        return
    slots = [i for i, css_file in enumerate(css_files) if _needs_css_position(css_file) is not None]
    ordered = sorted((css_files[i] for i in slots), key=_needs_css_position)
    result = list(css_files)
    for i, css_file in zip(slots, ordered):
        result[i] = css_file
    context["css_files"] = result


def setup(app: Sphinx) -> Dict[str, Any]:
    app.connect("config-inited", apply_defaults)
    # After atsphinx-pagefind, whose templates ours have to precede.
    app.connect("config-inited", apply_search_defaults, priority=900)
    # After pydata, which sets its own icon.
    app.connect("builder-inited", hide_headerlinks_from_search, priority=900)
    app.connect("html-page-context", order_needs_css)
    return {"version": "1.0", "parallel_read_safe": True, "parallel_write_safe": True}
