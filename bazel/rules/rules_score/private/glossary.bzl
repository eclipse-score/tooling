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

"""
Glossary build rule for S-CORE projects.

This rule accepts glossary sources as ``.rst`` files and publishes them
through ``SphinxSourcesInfo`` for the ``dependable_element`` documentation
assembly pipeline.
"""

load("//bazel/rules/rules_score/private:docs_tree.bzl", "assets_below_common_directory", "docs_tree", "document_entries")
load("//bazel/rules/rules_score/private:tags.bzl", "rules_score_tags")

# ============================================================================
# Private Rule Implementation
# ============================================================================

def _glossary_impl(ctx):
    """Implementation for ``glossary`` rule.

    Args:
        ctx: Rule context.

    Returns:
        List of providers including:
        - ``DefaultInfo`` with glossary source files
        - ``SphinxSourcesInfo`` with one entry per source file
    """

    assets = assets_below_common_directory(ctx.label, ctx.files.srcs)
    docs = docs_tree(
        ctx,
        "glossary",
        assets = assets,
        entries = document_entries("glossary", ctx.label, assets.keys()),
    )

    return [
        DefaultInfo(files = depset(ctx.files.srcs)),
        docs.info,
    ]

# ============================================================================
# Rule Definition
# ============================================================================

_glossary = rule(
    implementation = _glossary_impl,
    doc = "Collect glossary documentation files and expose them to Sphinx.",
    attrs = {
        "srcs": attr.label_list(
            allow_files = [".rst"],
            mandatory = True,
            doc = "Glossary source files (``.rst``).",
        ),
    },
)

# ============================================================================
# Public Macro
# ============================================================================

def glossary(name, srcs, **kwargs):
    """Define a glossary artifact for documentation assembly.

    The `.rst` sources are published through `SphinxSourcesInfo` for
    `dependable_element(glossary = [...])`. Requirements may then use
    `:term:` roles for the terms defined in them.

    Example:

    ```starlark
    glossary(
        name = "project_glossary",
        srcs = ["docs/glossary.rst"],
    )
    ```

    Source file (`docs/glossary.rst`):

    ```rst
    Glossary
    ========

    .. glossary::

        integrity level
            ASIL rating (QM, A, B, C, D) indicating required safety rigor.
    ```

    Args:
        name: {type}`str` Target name.
        srcs: {type}`list[label]` List of glossary source files (.rst).
        **kwargs: {type}`dict` Common Bazel attributes, including `visibility` and `tags`.
    """
    kwargs["tags"] = rules_score_tags(kwargs.get("tags"))

    _glossary(
        name = name,
        srcs = srcs,
        **kwargs
    )
