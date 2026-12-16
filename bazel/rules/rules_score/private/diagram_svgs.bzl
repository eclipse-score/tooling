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
"""The `DiagramRender` action: draws the `.puml` of a rule to SVG, without links.

`x.puml.score.svg` is staged beside `x.puml`; `clickable_plantuml` links and embeds it.
"""

load("//bazel/rules/rules_score/private:maturity.bzl", "is_development")
load("//bazel/rules/rules_score/private:sphinx_module.bzl", "HERMETIC_TOOL_ATTRS", "hermetic_tool_env")

SCORE_SVG_SUFFIX = ".score.svg"

DIAGRAM_RENDER_ATTRS = dict(
    HERMETIC_TOOL_ATTRS,
    _diagram_render = attr.label(
        default = Label("//bazel/rules/rules_score:diagram_render"),
        executable = True,
        cfg = "exec",
    ),
)

def draw_diagrams(ctx, view, staged, context = None, maturity = "release", origins = None):
    """Draws the `.puml` files of one view in one action.

    Args:
        ctx: Rule context with `DIAGRAM_RENDER_ATTRS`.
        view: Name of the view.
        staged: List of (File, path) of the files of the view in the docs tree.
        context: List of (File, path) of the files a diagram may `!include`, in the same tree.
            Defaults to `staged`.
        maturity: Finding policy for rejected diagrams.
        origins: Dict of the path of a diagram in the docs tree to the File findings name it by,
            where that is not the staged file. Defaults to the staged file.

    Returns:
        Struct with the drawn SVGs and the declared SARIF output.
    """
    diagrams = [
        (source, path, ctx.actions.declare_file("{}_svg/{}/{}{}".format(ctx.label.name, view, path, SCORE_SVG_SUFFIX)))
        for source, path in staged
        if source.extension == "puml"
    ]
    if not diagrams:
        return struct(drawn = [], sarif = None)

    # What a diagram may `!include`; editing a page draws nothing again.
    sources = {}
    for source, path in staged + (context or []):
        if source.extension in ["puml", "iuml"]:
            sources[path] = source

    origins = origins or {}
    spec = ctx.actions.declare_file("{}_svg/{}.json".format(ctx.label.name, view))
    sarif = ctx.actions.declare_file("{}_svg/{}_render.sarif".format(ctx.label.name, view))
    ctx.actions.write(spec, json.encode({
        "diagrams": [
            {"source": source.path, "path": path, "svg": svg.path, "origin": origins.get(path, source).short_path}
            for source, path, svg in diagrams
        ],
        "files": {path: source.path for path, source in sources.items()},
        "warn_only": is_development(maturity),
        "sarif": sarif.path,
    }))

    tool_files, env = hermetic_tool_env(ctx)
    ctx.actions.run(
        executable = ctx.executable._diagram_render,
        arguments = [spec.path],
        inputs = depset([spec] + sources.values() + tool_files),
        outputs = [svg for _, _, svg in diagrams] + [sarif],
        tools = [ctx.attr._plantuml.files_to_run, ctx.attr._graphviz.files_to_run],
        env = env,
        mnemonic = "DiagramRender",
        progress_message = "Drawing the %s diagrams of %%{label}" % view,
    )
    return struct(
        drawn = [(path + SCORE_SVG_SUFFIX, svg) for _, path, svg in diagrams],
        sarif = sarif,
    )
