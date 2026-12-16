# *******************************************************************************
# Copyright (c) 2025 Contributors to the Eclipse Foundation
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

"""
Unit Design build rules for S-CORE projects.

This module provides macros and rules for defining unit design documentation
following S-CORE process guidelines. Unit design documents describe the internal
design of a software unit including static and dynamic views.

PlantUML files (.puml) are drawn to SVG, which Sphinx links and embeds where a
page shows the diagram. The rule also invokes the PlantUML parser pipeline to
produce FlatBuffers outputs that can be consumed by verification tooling.
"""

load("//bazel/rules/rules_score:providers.bzl", "SphinxSourcesInfo", "UnitDesignInfo")
load("//bazel/rules/rules_score/private:diagram_svgs.bzl", "DIAGRAM_RENDER_ATTRS", "draw_diagrams")
load(
    "//bazel/rules/rules_score/private:docs_tree.bzl",
    "compute_relative_path",
    "filesets_at",
    "filesets_below_common_directory",
    "find_common_directory",
)
load("//bazel/rules/rules_score/private:maturity.bzl", "maturity_attr")
load("//bazel/rules/rules_score/private:puml_parser.bzl", "disambiguated_stems", "run_puml_parser")
load("//bazel/rules/rules_score/private:tags.bzl", "rules_score_tags")
load("//bazel/rules/rules_score/private:verbosity.bzl", "VERBOSITY_ATTR")

# ============================================================================
# Private Rule Implementation
# ============================================================================

def _unit_design_impl(ctx):
    """Implementation for unit_design rule.

    Collects unit design artifacts (RST documents and PlantUML diagrams) and
    provides them through the UnitDesignInfo and SphinxSourcesInfo providers.
    PlantUML files are parsed into FlatBuffers binaries and drawn to SVG.
    The `sarif` output group holds the SARIF findings of each view's parser
    action, `score_svg` the diagrams drawn without links.

    Args:
        ctx: Rule context

    Returns:
        List of providers including DefaultInfo, OutputGroupInfo, UnitDesignInfo,
        SphinxSourcesInfo
    """

    all_source_files = depset(
        transitive = [depset(ctx.files.static), depset(ctx.files.dynamic)],
    )

    # One `puml_cli` action per view; its diagrams resolve as one group and
    # the views never mix. Diagram type is autodetected.
    stems = disambiguated_stems(ctx, ctx.files.static + ctx.files.dynamic)
    static = run_puml_parser(
        ctx,
        ctx.files.static,
        stems,
        "static",
        progress_label = "{} (static)".format(ctx.label),
    )
    dynamic = run_puml_parser(
        ctx,
        ctx.files.dynamic,
        stems,
        "dynamic",
        progress_label = "{} (dynamic)".format(ctx.label),
    )
    static_fbs = depset(static.fbs)
    dynamic_fbs = depset(dynamic.fbs)

    sarif = [r.sarif for r in (static, dynamic) if r.sarif]

    # One `DiagramRender` action per view.
    sources = all_source_files.to_list()
    common_dir = find_common_directory(sources)

    # Both views share one docs layout, so a diagram may include files of the other.
    context = [(f, compute_relative_path(f, common_dir)) for f in sources]
    drawn = []
    for view, files in [("static", ctx.files.static), ("dynamic", ctx.files.dynamic)]:
        staged = [(f, compute_relative_path(f, common_dir)) for f in files]
        rendered = draw_diagrams(ctx, view, staged, context, maturity = ctx.attr.maturity)
        drawn.extend(rendered.drawn)
        if rendered.sarif:
            sarif.append(rendered.sarif)

    return [
        DefaultInfo(files = all_source_files),
        OutputGroupInfo(sarif = depset(sarif), score_svg = depset([svg for _, svg in drawn])),
        UnitDesignInfo(
            static = static_fbs,
            dynamic = dynamic_fbs,
            name = ctx.label.name,
            maturity = ctx.attr.maturity,
        ),
        # No pages of its own: the unit places these files beside its page.
        SphinxSourcesInfo(
            entries = [],
            files = depset(
                filesets_below_common_directory("unit_design", ctx.label, sources) +
                filesets_at("unit_design", ctx.label, drawn),
            ),
            srcs = all_source_files,
            deps = all_source_files,
            aux_srcs = depset(),
        ),
    ]

# ============================================================================
# Rule Definition
# ============================================================================

_unit_design = rule(
    implementation = _unit_design_impl,
    doc = "Collects unit design documents and diagrams for S-CORE process compliance. " +
          "PlantUML files are drawn to SVG and parsed to FlatBuffers.",
    attrs = dict(
        DIAGRAM_RENDER_ATTRS,
        static = attr.label_list(
            allow_files = [".puml", ".svg", ".rst", ".md"],
            mandatory = False,
            doc = "Static unit design diagrams (class diagrams, etc.). " +
                  "All diagrams of this view resolve as one group: an overview " +
                  "and its detail files merge by element id.",
        ),
        dynamic = attr.label_list(
            allow_files = [".puml", ".svg", ".rst", ".md"],
            mandatory = False,
            doc = "Dynamic unit design diagrams (sequence diagrams, etc.). " +
                  "All diagrams of this view resolve as one group: a participant " +
                  "a scenario references but does not declare resolves to the " +
                  "declaration in a shared cast file of the view.",
        ),
        maturity = maturity_attr(
            doc = "'release' (default) fails the docs build on diagrams PlantUML rejects; " +
                  "'development' embeds the error SVG, warns and reports SARIF.",
        ),
        _puml_parser = attr.label(
            default = Label("//plantuml/parser:parser"),
            executable = True,
            cfg = "exec",
            doc = "PlantUML parser tool that generates FlatBuffers from .puml files",
        ),
        **VERBOSITY_ATTR
    ),
)

# ============================================================================
# Public Macro
# ============================================================================

def unit_design(
        name,
        static = [],
        dynamic = [],
        maturity = "release",
        **kwargs):
    """Define unit design following S-CORE process guidelines.

    Unit design documents describe the internal design of a software unit,
    including both static and dynamic views. Static views show the structural
    organization (classes, data types), while dynamic views show the behavioral
    aspects (sequences, state transitions).

    Include the PlantUML diagram file (``.puml``) together with an RST wrapper
    that references it via ``.. uml::`` so that Sphinx renders the diagram.
    Unit design diagrams are also parsed into FlatBuffers during the build.

    RST Fragment Convention:
        Design RST and Markdown files are inlined into the generated unit page
        via ``.. include::``.  Because the parent document already uses ``=``
        (section title) and ``-`` (subsection), any title inside the design
        RST **must** use a heading character that has not yet appeared — such
        as ``^`` — so it becomes a sub-subsection rather than a top-level
        section.  Diagrams and images are staged next to the unit page, so
        reference them by basename::

            My Diagram Title
            ^^^^^^^^^^^^^^^^

            .. uml:: my_diagram.puml

    Example:

    ```starlark
    unit_design(name = "design", static = ["class_diagram.rst", "class_diagram.puml"])
    ```

    Args:
        name: {type}`str` The name of the unit design target.
        static: {type}`list[label]` Optional list of labels to diagram files (.puml,
            .svg) or documentation files (.rst, .md) containing static
            design views such as class diagrams. Include both the RST wrapper
            and the referenced .puml file(s) together.
        dynamic: {type}`list[label]` Optional list of labels to diagram files (.puml,
            .svg) or documentation files (.rst, .md) containing dynamic
            design views such as sequence diagrams.
        maturity: {type}`str` ``"release"`` (default) fails the docs build on PlantUML
            rejections; ``"development"`` embeds the error SVG and reports a warning and SARIF.
        **kwargs: {type}`dict` Common Bazel attributes, including `visibility` and `tags`.
    """
    kwargs["tags"] = rules_score_tags(kwargs.get("tags"))

    _unit_design(
        name = name,
        static = static,
        dynamic = dynamic,
        maturity = maturity,
        **kwargs
    )
