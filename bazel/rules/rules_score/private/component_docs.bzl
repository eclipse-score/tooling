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
"""Documentation subtree of a component: its page, above its requirements, subcomponents and units."""

load("//bazel/rules/rules_score/private:docs_layout.bzl", "doc_path", "page_name", "relpath")
load("//bazel/rules/rules_score/private:docs_rst.bzl", "rst")
load("//bazel/rules/rules_score/private:docs_tree.bzl", "docs_tree")
load("//bazel/rules/rules_score/private:maturity.bzl", "maturity_stamp")

def render_component_pages(label, requirement_entries, component_entries, unit_entries, from_doc, maturity):
    """Returns the pages of a component: its own, and one per group of what it contains.

    Args:
        label: Label of the component.
        requirement_entries: Doc paths of its requirement pages.
        component_entries: Doc paths of the pages of its nested components.
        unit_entries: Doc paths of the pages of its units.
        from_doc: Doc path of the component page.
        maturity: Maturity of the component.

    Returns:
        Dict from file name to page content.
    """
    pages = {}
    groups = []
    sections = []
    for name, title, entries in [
        ("requirements", "Requirements", requirement_entries),
        ("subcomponents", "Subcomponents", component_entries),
        ("units", "Units", unit_entries),
    ]:
        if not entries:
            continue

        # Relative: an absolute "/..." would resolve against the root of
        # whatever Sphinx tree embeds this page.
        items = [rst.item(page_name(entry), relpath(from_doc, entry)) for entry in entries]

        # A page of its own, because the sidebar does not nest by headings.
        pages[name + ".rst"] = rst.page(title, [rst.overview(items)])
        groups.append(name)
        sections.append(rst.section(title, [rst.cards(items)]))

    pages["index.rst"] = rst.page(label.name, [
        [rst.label(label)],
        maturity_stamp(maturity),
        rst.toctree(groups, maxdepth = None, hidden = True),
    ] + sections)
    return pages

def component_docs(ctx, requirements, components, units):
    """Declares the documentation subtree of a component.

    Args:
        ctx: Rule context of the component.
        requirements: `SphinxSourcesInfo` of its component requirements.
        components: `SphinxSourcesInfo` of its nested components.
        units: `SphinxSourcesInfo` of its units.

    Returns:
        Result of `docs_tree()`.
    """

    def entries(infos):
        return [entry for info in infos for entry in info.entries]

    pages = render_component_pages(
        ctx.label,
        entries(requirements),
        entries(components),
        entries(units),
        doc_path("component", ctx.label),
        ctx.attr.maturity,
    )
    return docs_tree(
        ctx,
        "component",
        pages = pages,
        children = requirements + components + units,
    )
