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

import gc
import re
from pathlib import Path
from typing import Any

from bazel_sphinx_needs import load_external_needs
from docutils import nodes
from plantuml_lexer import PlantUmlLexer
from sphinx.errors import ExtensionError
from sphinx_conf_helpers import init_hermetic_tools
from trlc_lexer import TrlcLexer

_PLANTUML_SUFFIXES = (".puml", ".plantuml", ".iuml")
MATURITY_FIELD = "score-maturity"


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


def enable_llms_txt(app: Any, config: Any) -> None:
    """Load sphinx-llms-txt when `score_llms_txt` is set.

    The plugin has no off switch, so it is only loaded on request. It does
    nothing for builders other than html and dirhtml. Links point to the page
    sources copied into `_sources/`, unless conf.py or `-D` sets a template.
    """
    if not config.score_llms_txt:
        return
    option = "llms_txt_uri_template"
    if option not in config._raw_config and option not in config.overrides:  # noqa: SLF001  no public API for "set by conf.py"
        config.llms_txt_uri_template = "_sources/{docname}{suffix}{sourcelink_suffix}"
    app.setup_extension("sphinx_llms_txt")


def enable_bzl_domain(app: Any, config: Any) -> None:
    """Load the Starlark domain and MyST syntax when requested."""
    if not config.score_bzl_domain:
        return
    if "myst_parser" not in app.extensions:
        raise ExtensionError("score_bzl_domain requires myst_parser")
    app.setup_extension("sphinx_bzl.bzl")
    extensions = list(config.myst_enable_extensions)
    for extension in ("fieldlist", "deflist"):
        if extension not in extensions:
            extensions.append(extension)
    config.myst_enable_extensions = extensions


_ABSOLUTE_IMAGE_LINK = re.compile(r"(?<![\w.\-/])/_images/")


def finish_llms_txt(app: Any, exception: Exception | None) -> None:
    """Check llms.txt exists and make the image links of llms-full.txt relative."""
    if exception is not None or "sphinx_llms_txt" not in app.extensions:
        return
    if app.builder.name not in ("html", "dirhtml"):
        return
    outdir = Path(app.outdir)
    if not (outdir / "llms.txt").is_file():
        raise ExtensionError("sphinx_llms_txt did not produce llms.txt")
    full = outdir / "llms-full.txt"
    if full.is_file():
        full.write_text(_ABSOLUTE_IMAGE_LINK.sub("_images/", full.read_text(encoding="utf-8")), encoding="utf-8")


def highlight_plantuml_includes(app: Any, doctree: Any) -> None:  # noqa: ARG001  Sphinx event signature
    """Highlight included PlantUML files that carry no explicit language."""
    for node in doctree.findall(nodes.literal_block):
        if str(node.get("source", "")).endswith(_PLANTUML_SUFFIXES) and node.get("language", "default") in (
            "default",
            "text",
            "none",
        ):
            node["language"] = "plantuml"


def insert_maturity_stamp(app: Any, doctree: Any) -> None:
    """Show the maturity a page declares with the file-wide metadata `:score-maturity:` as a stamp.

    The stamp follows the first title; score_theme styles it.
    """
    maturity = app.env.metadata[app.env.docname].get(MATURITY_FIELD)
    section = next(doctree.findall(nodes.section), None)
    if not maturity or section is None:
        return
    stamp = nodes.paragraph(
        "", "", nodes.Text("Maturity: "), nodes.strong("", maturity), classes=["score-stamp", f"score-stamp-{maturity}"]
    )
    section.insert(1, stamp)


# Doctrees are large and cyclic; with the default thresholds the full collections that scan them dominate the build.
_GC_THRESHOLD = (100_000, 50, 100)
_saved_gc: dict[str, Any] = {}


def tune_gc(app: Any, *args: Any) -> None:
    """Raise the GC thresholds; forked read/write workers inherit them."""
    _saved_gc.setdefault("threshold", gc.get_threshold())
    gc.set_threshold(*_GC_THRESHOLD)


def freeze_gc_before_read(app: Any, *args: Any) -> None:
    """Exclude the objects of the setup from the collections of the read phase."""
    gc.collect()
    gc.freeze()


def freeze_gc_before_write(app: Any, *args: Any) -> None:
    """Exclude the read environment from the collections of the write phase."""
    gc.collect()
    gc.freeze()


def restore_gc(app: Any, *args: Any) -> None:
    """Restore the thresholds and unfreeze every object, also those frozen before the build."""
    gc.unfreeze()
    gc.set_threshold(*_saved_gc.pop("threshold", gc.get_threshold()))


def setup(app: Any) -> dict[str, Any]:
    """
    Sphinx setup hook to register event listeners.

    Args:
        app: Sphinx application object

    Returns:
        Extension metadata dictionary
    """
    app.connect("config-inited", init_external_needs)
    app.connect("config-inited", init_hermetic_tools)
    app.connect("builder-inited", tune_gc)
    app.connect("env-before-read-docs", freeze_gc_before_read)
    app.connect("write-started", freeze_gc_before_write)
    app.connect("build-finished", restore_gc)
    app.add_lexer("trlc", TrlcLexer)
    app.add_lexer("plantuml", PlantUmlLexer)
    app.add_lexer("puml", PlantUmlLexer)
    app.connect("doctree-read", highlight_plantuml_includes)
    # After the metadata collector has read the page.
    app.connect("doctree-read", insert_maturity_stamp, priority=900)
    app.add_config_value("score_llms_txt", False, "env", bool)
    app.connect("config-inited", enable_llms_txt)
    app.add_config_value("score_bzl_domain", False, "env", bool)
    app.connect("config-inited", enable_bzl_domain)
    # After sphinx_llms_txt writes its files (default priority 500).
    app.connect("build-finished", finish_llms_txt, priority=900)

    return {
        "version": "1.0",
        "parallel_read_safe": True,
        "parallel_write_safe": True,
    }
