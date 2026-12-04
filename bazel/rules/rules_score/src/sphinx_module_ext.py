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
#
"""Sphinx extension entry point for loading external (cross-module) needs
and resolving hermetic tool paths.

Registered by listing "sphinx_module_ext" in conf.py's `extensions = [...]`;
Sphinx then auto-invokes `setup(app)` below, no manual wiring required. This
is the counterpart to bazel_sphinx_needs.py, which offers the same
find_workspace_root()/load_external_needs() logic for conf.py authors who
prefer to import and wire it up explicitly instead of registering an
extension. See bazel_sphinx_needs.py's module docstring for that alternative.
"""

import os
import sys
from pathlib import Path
from typing import Any, Dict

from bazel_sphinx_needs import load_external_needs
from docutils import nodes
from sphinx.errors import ExtensionError
from sphinx_conf_helpers import init_hermetic_tools


def init_external_needs(app: Any, config: Any) -> None:
    """
    Initialize external needs configuration.

    "config-inited" fires with cwd == execroot, not confdir -- Sphinx's
    chdir(confdir) only wraps evaluating conf.py itself, and that context
    has already exited by the time this listener runs. needs_external_needs.json
    lives beside conf.py in confdir, so it must be looked up explicitly.

    Args:
        app: Sphinx application object
        config: Sphinx configuration object
    """

    config.needs_external_needs = load_external_needs(Path(app.confdir))


def export_python_path(app: Any, config: Any) -> None:
    """Hand sys.path to the Markdown sub-build of sphinx-llm.

    sphinx-llm starts a second Sphinx build with sys.executable, which under
    Bazel finds no packages by itself.
    """
    if "sphinx_llm.txt" not in app.extensions or not config.llms_txt_enabled:
        return
    os.environ["PYTHONPATH"] = os.pathsep.join(os.path.abspath(path) for path in sys.path if path)


def drop_markdown_comments(app: Any, doctree: nodes.document, _docname: str) -> None:
    """Leave comments out of the Markdown pages.

    The "#" lines of a license header would be read as the page title.
    """
    if app.builder.format == "markdown":
        for comment in list(doctree.findall(nodes.comment)):
            comment.parent.remove(comment)


def check_llms_txt(app: Any, exception: Exception | None) -> None:
    """Fail the build when sphinx-llm produced no llms.txt.

    sphinx-llm only logs a failed Markdown sub-build.
    """
    if (
        exception is not None
        or "sphinx_llm.txt" not in app.extensions
        or not app.config.llms_txt_enabled
        or app.builder.name not in ("html", "dirhtml")
    ):
        return
    if not (Path(app.outdir) / "llms.txt").is_file():
        raise ExtensionError("sphinx-llm did not produce llms.txt; see the Markdown sub-build errors above")


def check_pagefind_index(app: Any, exception: Exception | None) -> None:
    """Fail the build when atsphinx-pagefind produced no search index.

    atsphinx-pagefind ignores the exit code of the pagefind binary.
    """
    if exception is not None or "atsphinx.pagefind" not in app.extensions:
        return
    if not (Path(app.outdir) / app.config.pagefind_directory / "pagefind-entry.json").is_file():
        raise ExtensionError("pagefind did not produce a search index; check the pagefind-bin package")


def setup(app: Any) -> Dict[str, Any]:
    """
    Sphinx setup hook to register event listeners.

    Args:
        app: Sphinx application object

    Returns:
        Extension metadata dictionary
    """
    app.connect("config-inited", init_external_needs)
    app.connect("config-inited", init_hermetic_tools)
    app.connect("config-inited", export_python_path)
    app.connect("doctree-resolved", drop_markdown_comments)
    # After sphinx-llm combines its builds (priority 101) and atsphinx-pagefind indexes (500).
    app.connect("build-finished", check_llms_txt, priority=900)
    app.connect("build-finished", check_pagefind_index, priority=900)

    return {
        "version": "1.0",
        "parallel_read_safe": True,
        "parallel_write_safe": True,
    }
