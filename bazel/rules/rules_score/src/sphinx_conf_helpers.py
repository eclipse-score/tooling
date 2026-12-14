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
"""Shared conf.py building blocks for score_tooling Sphinx consumers.

Every module/repo that supplies its own `conf_template` to
`score_sphinx_toolchain()` (rather than using score_tooling's default one)
currently has to re-derive several non-obvious pieces of Bazel/Sphinx
plumbing from scratch. This module consolidates them so a custom conf.py can
import it and only set what it actually wants to customize (extensions,
theme, etc.):

- Hermetic PlantUML / Graphviz / FTA-metamodel resolution. The env vars this
  reads (PLANTUML_BIN, GRAPHVIZ_DOT, FTA_METAMODEL_DIR,
  PLANTUML_FONTCONFIG_DIR) are set unconditionally by `hermetic_tool_env()`
  in sphinx_module.bzl for every SphinxNeedsBuild/SphinxHtmlBuild action,
  regardless of which toolchain or conf_template is in effect - so this
  works for any consumer without extra Bazel wiring. See
  docs/development/tooling_architecture.rst §"Hermetic tool path resolution".
- sphinx-needs external-needs loading, re-exported from bazel_sphinx_needs
  rather than re-derived (see that module's docstring for the JSON format).
- The sphinx-needs type/option/link schema loaded from the upstream S-CORE
  metamodel, so custom conf.py files can't silently drift from it.
- A few small shared constants (exclude patterns, suppressed warnings, MyST
  extensions) that encode otherwise-easy-to-miss Bazel-sandbox behavior.
"""

import importlib
import logging
import os
import subprocess
import tempfile
from typing import Any

from bazel_sphinx_needs import (
    load_external_needs,
    log_config_info,
    setup_sphinx_extension,
)

logger = logging.getLogger(__name__)

# ---------------------------------------------------------------------------
# Shared constants
# ---------------------------------------------------------------------------

# Bazel-sandbox artifacts that must never be treated as doc sources.
DEFAULT_EXCLUDE_PATTERNS: list[str] = [
    "bazel-*",
    ".venv*",
]

# The needs builder phase runs against only the static docs/ checkout;
# generated files (trlc_rst outputs, renamed_srcs, docs_library_deps) live in
# bazel-out/ and are invisible to it, producing cosmetic toc.not_readable
# warnings. Safe to suppress there: the needs builder (sphinx-needs
# NeedsBuilder) only captures `.. need::` directives, so needs.json content is
# unaffected by missing toctree targets.
#
# This must NOT be applied to the HTML phase: it relocates every file into one
# staging directory first, so a toc.not_readable warning there means a
# genuinely broken toctree entry (typo, moved/renamed file), not a cosmetic
# artifact of the needs phase's incomplete tree. Suppressing it globally would
# silence real dead links. Use suppress_warnings_for_builder() to scope it.
NEEDS_PHASE_SUPPRESS_WARNINGS: list[str] = ["toc.not_readable"]


def suppress_warnings_for_builder(builder: str) -> list[str]:
    """Return the `suppress_warnings` list appropriate for the given Sphinx builder.

    Only the `needs` builder's known-cosmetic toc.not_readable warnings are
    suppressed (see NEEDS_PHASE_SUPPRESS_WARNINGS); every other builder,
    notably `html`, gets no suppression so a genuinely broken toctree entry
    is reported.
    """
    return NEEDS_PHASE_SUPPRESS_WARNINGS if builder == "needs" else []


# Deprecated: kept only so a custom `conf_template` (score_sphinx_toolchain's
# conf_template attr is overridable — see sphinx_toolchain.bzl) that still
# references this pre-existing unconditional constant doesn't hard-fail with
# AttributeError at conf.py exec time. This unconditionally suppresses
# toc.not_readable for BOTH phases, which is the bug fixed above — new
# templates must use suppress_warnings_for_builder() instead, which scopes the
# suppression to the needs phase only.
DEFAULT_SUPPRESS_WARNINGS: list[str] = NEEDS_PHASE_SUPPRESS_WARNINGS

DEFAULT_MYST_ENABLE_EXTENSIONS: list[str] = ["colon_fence"]


# ---------------------------------------------------------------------------
# Hermetic tool resolution: PlantUML, Graphviz, FTA metamodel include path
# ---------------------------------------------------------------------------


def resolve_graphviz_dot(required: bool = True) -> str | None:
    """Resolve the hermetic Graphviz `dot` wrapper path from GRAPHVIZ_DOT.

    Args:
        required: If True (default), raise ValueError when GRAPHVIZ_DOT is
            unset - matches the default template's fail-loud contract, so a
            missing hermetic tool is a build error, not a silently degraded
            diagram. Pass False only if the caller has a real fallback
            rendering path and genuinely wants to continue without it.
    """
    path = os.environ.get("GRAPHVIZ_DOT")
    if not path:
        msg = (
            "GRAPHVIZ_DOT environment variable is not set. It must point at "
            "the //third_party/docs_runtime:dot hermetic wrapper and is "
            "normally provided by the sphinx_module Bazel rule. If you are "
            "invoking Sphinx outside that rule, set GRAPHVIZ_DOT to the "
            "hermetic dot wrapper path."
        )
        if required:
            raise ValueError(msg)
        logger.warning(msg)
        return None
    resolved = os.path.abspath(path)
    logger.debug(
        "graphviz dot resolved: %s (rloc: %s)",
        resolved,
        os.environ.get("GRAPHVIZ_DOT_RLOC", "n/a"),
    )
    return resolved


def check_graphviz_dot(dot: str) -> None:
    """Fail if *dot* cannot lay out a graph: PlantUML then uses its own layout and reports nothing."""
    try:
        subprocess.run([dot, "-Tsvg"], input=b"digraph { a -> b }", capture_output=True, check=True, timeout=60)
    except (OSError, subprocess.SubprocessError) as error:
        detail = (getattr(error, "stderr", None) or b"").decode(errors="replace").strip()
        raise RuntimeError(f"Graphviz dot does not run: {dot}: {error} {detail}".rstrip()) from error


def resolve_fta_metamodel_dir() -> str:
    """Resolve the directory containing fta_metamodel.puml from
    FTA_METAMODEL_DIR, or "" (with a warning) if it isn't set.
    """
    raw = os.environ.get("FTA_METAMODEL_DIR", "")
    if not raw:
        logger.warning(
            "FTA_METAMODEL_DIR is not set; FTA diagrams using !include fta_metamodel.puml will fail to render."
        )
        return ""
    resolved = os.path.abspath(raw)
    logger.debug("fta_metamodel include path: %s", resolved)
    return resolved


def resolve_plantuml_fontconfig() -> str | None:
    """Resolve a ready-to-use sun.awt.FontConfiguration properties file from
    PLANTUML_FONTCONFIG_DIR, or None (with a warning) if it can't be built.

    OpenJDK on Linux normally builds its logical-font (Serif, SansSerif, ...)
    mapping by querying the native libfontconfig library and the host's
    installed fonts. In a minimal container/toolchain with neither, that
    query fails, and -- because there's also no fontconfig.properties bundled
    with the JDK to fall back to -- PlantUML crashes the first time it asks
    for any font metric with "Fontconfig head is null, check your fonts or
    fonts configuration" (surfaced early by Run.forceOpenJdkResourceLoad).
    -Djava.awt.headless=true does not avoid this; the failing font-manager
    init happens regardless of headless mode.

    PLANTUML_FONTCONFIG_DIR (set by sphinx_module.bzl's hermetic_tool_env())
    points at a directory containing `fontconfig.properties.tpl` (a
    sun.awt.FontConfiguration properties template with a `{font_path}`
    placeholder) and the bundled `LiberationSans-Regular.ttf` fallback font -- see
    //third_party/plantuml:fontconfig_fallback. This substitutes the font's
    resolved absolute path into the template and writes the result to a
    fresh temp file, since the template and font, while always siblings on
    disk, can't reference each other by a fixed relative path: the JVM
    resolves a properties file's `filename.*` values against its own current
    working directory, not the properties file's location, and that
    directory varies with the Bazel sandbox/runfiles layout of whichever
    action executes PlantUML.

    Returns:
        Absolute path to the generated properties file, or None if
        PLANTUML_FONTCONFIG_DIR is unset or fontconfig.properties.tpl is
        missing from it (a warning is logged either way).
    """
    raw = os.environ.get("PLANTUML_FONTCONFIG_DIR", "")
    if not raw:
        logger.warning(
            "PLANTUML_FONTCONFIG_DIR is not set; PlantUML may crash with "
            '"Fontconfig head is null" in environments without a native '
            "fontconfig library and fonts installed."
        )
        return None

    fontconfig_dir = os.path.abspath(raw)
    template_path = os.path.join(fontconfig_dir, "fontconfig.properties.tpl")
    font_path = os.path.join(fontconfig_dir, "LiberationSans-Regular.ttf")
    try:
        with open(template_path, encoding="utf-8") as f:
            template = f.read()
    except OSError as e:
        logger.warning("Failed to read PlantUML fontconfig template %s: %s", template_path, e)
        return None

    resolved = template.replace("{font_path}", font_path)
    with tempfile.NamedTemporaryFile(
        mode="w",
        suffix=".properties",
        prefix="plantuml-fontconfig-",
        delete=False,
        encoding="utf-8",
    ) as out:
        out.write(resolved)
        properties_path = out.name

    logger.debug("plantuml fontconfig fallback resolved: %s (font: %s)", properties_path, font_path)
    return properties_path


def resolve_plantuml_command(required: bool = True, graphviz_dot_path: str | None = None) -> str | None:
    """Build the full `plantuml` conf.py setting.

    Combines PLANTUML_BIN with the FTA metamodel include path, the hermetic
    Graphviz dot, and the hermetic fontconfig fallback, exactly matching the
    default template's configuration. Pair this with
    `plantuml_output_format = "svg_obj"` in conf.py (a fixed literal, not
    tool-path dependent, so it isn't derived here).

    Args:
        required: See `resolve_graphviz_dot`. Also governs whether a missing
            PLANTUML_BIN raises or warns-and-returns-None.
        graphviz_dot_path: If the caller already resolved GRAPHVIZ_DOT (e.g.
            to also set conf.py's own `graphviz_dot` for sphinx.ext.graphviz),
            pass it here to reuse that value instead of re-resolving (and
            re-logging) it. If None (default), resolves it internally.
    """
    plantuml_bin = os.environ.get("PLANTUML_BIN")
    if not plantuml_bin:
        msg = (
            "PLANTUML_BIN environment variable is not set. It must point at "
            "the //third_party/plantuml:plantuml launcher and is normally "
            "provided by the sphinx_module Bazel rule. If you are invoking "
            "Sphinx outside that rule, set PLANTUML_BIN to the plantuml "
            "binary path."
        )
        if required:
            raise ValueError(msg)
        logger.warning(msg)
        return None

    plantuml_path = os.path.abspath(plantuml_bin)
    logger.debug(
        "plantuml resolved: %s (rloc: %s)",
        plantuml_path,
        os.environ.get("PLANTUML_BIN_RLOC", "n/a"),
    )

    fta_dir = resolve_fta_metamodel_dir()
    include_flag = f" --jvm_flag=-Dplantuml.include.path={fta_dir}" if fta_dir else ""

    fontconfig_properties = resolve_plantuml_fontconfig()
    fontconfig_flag = f" --jvm_flag=-Dsun.awt.fontconfig={fontconfig_properties}" if fontconfig_properties else ""

    dot_path = graphviz_dot_path if graphviz_dot_path is not None else resolve_graphviz_dot(required=required)
    layout_flag = f" -graphvizdot {dot_path}" if dot_path else ""

    return f"{plantuml_path}{include_flag}{fontconfig_flag}{layout_flag}"


def init_hermetic_tools(app: Any, config: Any) -> None:  # noqa: ARG001  Sphinx event signature
    """Sphinx "config-inited" listener: resolve the hermetic PlantUML/Graphviz
    tool paths into config.graphviz_dot / config.plantuml.

    Must run as a "config-inited" listener, not a module-level conf.py
    assignment. Sphinx's chdir(confdir) (see sphinx.config.eval_config_file)
    only wraps evaluating conf.py itself, so cwd is back at the execroot by
    the time "config-inited" fires -- which is exactly what
    resolve_graphviz_dot()/resolve_plantuml_command()'s internal
    os.path.abspath() calls need, since sphinx_module.bzl's
    hermetic_tool_env() hands them execroot-relative paths. A module-level
    call running inside the chdir would resolve those paths against confdir
    instead, silently producing a wrong (but plausible-looking) absolute
    path. Mirrors sphinx_module_ext.py's init_external_needs, which fixes
    the identical cwd mismatch for needs_external_needs.json.

    config.graphviz_dot / config.plantuml are config values already
    registered by sphinx.ext.graphviz / sphinxcontrib.plantuml's own
    setup() (via app.add_config_value); this only overrides their value,
    the same pattern sphinx_module_ext.py uses for config.needs_external_needs.

    Args:
        app: Sphinx application object (unused; kept for the "config-inited"
            listener signature).
        config: Sphinx configuration object.
    """
    graphviz_dot = resolve_graphviz_dot()
    check_graphviz_dot(graphviz_dot)
    config.graphviz_dot = graphviz_dot
    config.plantuml = resolve_plantuml_command(graphviz_dot_path=graphviz_dot)
    # Lets clickable_plantuml see whether the command is replaced afterwards.
    config.score_plantuml_command = config.plantuml


# ---------------------------------------------------------------------------
# sphinx-needs schema, loaded from the upstream S-CORE metamodel
# ---------------------------------------------------------------------------


def load_metamodel_needs_schema() -> dict[str, Any]:
    """Load the needs_types/needs_extra_options/needs_extra_links/
    needs_id_regex schema from score_metamodel, so a custom conf.py can't
    silently drift from the upstream S-CORE process description.

    score_metamodel is intentionally NOT loaded as a Sphinx extension here
    (i.e. via `extensions = [..., "score_metamodel"]`) - doing so registers
    validation hooks (mandatory options, prohibited words, link pattern
    checks) that do bare `from score_metamodel import ...` imports requiring
    src/extensions/ on sys.path, which is only set up by aspect_rules_py's
    venv mechanism and not guaranteed here. Calling
    load_metamodel_data() directly instead gets only the type/option/regex
    data, without activating those hooks.

    Returns a dict with keys `needs_types`, `needs_extra_options`,
    `needs_extra_links`, `needs_id_regex` - assign each directly in conf.py:

        _schema = load_metamodel_needs_schema()
        needs_types = _schema["needs_types"]
        needs_extra_options = _schema["needs_extra_options"]
        needs_extra_links = _schema["needs_extra_links"]
        needs_id_regex = _schema["needs_id_regex"]

    Falls back to an empty schema (with a warning) if score_metamodel isn't
    a dependency of the calling conf.py's toolchain binary.
    """
    fallback_id_regex = "^[A-Za-z0-9_-]{6,}"
    try:
        yaml_parser = importlib.import_module("src.extensions.score_metamodel.yaml_parser")
        load_metamodel_data = yaml_parser.load_metamodel_data
    except (ImportError, AttributeError) as e:
        # AttributeError: score_metamodel too old to provide load_metamodel_data.
        logger.warning("score_metamodel not available (%s); using minimal needs_types fallback", e)
        return {
            "needs_types": [],
            "needs_extra_options": [],
            "needs_extra_links": [],
            "needs_id_regex": fallback_id_regex,
        }
    metamodel = load_metamodel_data()
    return {
        "needs_types": metamodel.needs_types,
        "needs_extra_options": metamodel.needs_extra_options,
        "needs_extra_links": metamodel.needs_extra_links,
        "needs_id_regex": fallback_id_regex,
    }


# Names marked "re-exported" come from bazel_sphinx_needs, so consumers only
# need one import for both needs-loading and hermetic-tool concerns.
__all__ = [
    "DEFAULT_EXCLUDE_PATTERNS",
    "DEFAULT_MYST_ENABLE_EXTENSIONS",
    "DEFAULT_SUPPRESS_WARNINGS",  # deprecated, see definition
    "NEEDS_PHASE_SUPPRESS_WARNINGS",
    "init_hermetic_tools",
    "load_external_needs",  # re-exported
    "load_metamodel_needs_schema",
    "log_config_info",  # re-exported
    "resolve_fta_metamodel_dir",
    "resolve_graphviz_dot",
    "resolve_plantuml_command",
    "setup_sphinx_extension",  # re-exported
    "suppress_warnings_for_builder",
]
