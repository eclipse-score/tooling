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

load("//bazel/rules/rules_score/private:docs_layout.bzl", "TEST_CASE_COVERAGE_DOC", "doc_path", "page_name", "relpath")
load("//bazel/rules/rules_score/private:docs_rst.bzl", "rst")
load("//bazel/rules/rules_score/private:docs_tree.bzl", "docs_tree")
load("//bazel/rules/rules_score/private:maturity.bzl", "maturity_metadata")

def render_component_pages(label, requirement_entries, component_entries, unit_entries, has_coverage, from_doc, maturity, documentation_pages = []):
    """Returns the pages of a component: its own, and one per group of what it contains.

    Args:
        label: Label of the component.
        requirement_entries: Doc paths of its requirement pages.
        component_entries: Doc paths of the pages of its nested components.
        unit_entries: Doc paths of the pages of its units.
        has_coverage: Whether the component has a test case coverage lock, and so a page in the
            traceability report to link to.
        from_doc: Doc path of the component page.
        maturity: Maturity of the component.
        documentation_pages: Doc paths of pages staged under ``test_specifications/``.
            These are not component requirements.

    Returns:
        Dict from file name to page content.
    """
    pages = {}
    groups = []
    sections = []
    for name, title, icon, entries in [
        ("requirements", "Requirements", "list-unordered", requirement_entries),
        ("test_specifications", "Test Specifications", "checklist", documentation_pages),
        ("subcomponents", "Subcomponents", "package", component_entries),
        ("units", "Units", "file-code", unit_entries),
    ]:
        if not entries:
            continue

        # Relative: an absolute "/..." would resolve against the root of
        # whatever Sphinx tree embeds this page.
        items = [rst.item(page_name(entry), relpath(from_doc, entry), icon) for entry in entries]

        # A page of its own, because the sidebar does not nest by headings.
        pages[name + ".rst"] = rst.page(title, [rst.overview(items)])
        groups.append(name)
        sections.append(rst.section(title, [rst.cards(items)]))
    if has_coverage:
        coverage = rst.item(
            "Traceability report",
            relpath(from_doc, TEST_CASE_COVERAGE_DOC),
            "checklist",
            "Which test cases cover which component requirements.",
        )
        sections.append(rst.section("Test Case Coverage", [rst.cards([coverage])]))
    pages["index.rst"] = rst.page(label.name, [
        [rst.label(label)],
        rst.toctree(groups, maxdepth = None, hidden = True),
    ] + sections, maturity_metadata(maturity))
    return pages

def component_docs(ctx, requirements, components, units, documentation = []):
    """Declares the documentation subtree of a component.

    Args:
        ctx: Rule context of the component.
        requirements: `SphinxSourcesInfo` of its component requirements.
        components: `SphinxSourcesInfo` of its nested components.
        units: `SphinxSourcesInfo` of its units.
        documentation: RST or Markdown files staged under Test Specifications.
            They are not component requirements and do not enter the trace report.

    Returns:
        Result of `docs_tree()`.
    """

    def entries(infos):
        return [entry for info in infos for entry in info.entries]

    pages_to_stage = [page for page in documentation if page.extension in ["md", "rst"]]
    pages = render_component_pages(
        ctx.label,
        entries(requirements),
        entries(components),
        entries(units),
        ctx.file.test_case_coverage_lock != None,
        doc_path("component", ctx.label),
        ctx.attr.maturity,
        [
            doc_path("component", ctx.label, "test_specifications/" + page.basename.removesuffix("." + page.extension))
            for page in pages_to_stage
        ],
    )
    return docs_tree(
        ctx,
        "component",
        pages = pages,
        assets = {"test_specifications/" + page.basename: page for page in pages_to_stage},
        children = requirements + components + units,
    )
