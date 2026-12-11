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
"""Sphinx pages of a dependable element: sections and the index.

The `render_*` functions are pure and return the content of a page.
"""

load("@tooling_provenance//:provenance.bzl", "TOOLING_VERSION")
load("//bazel/rules/rules_score/private:docs_layout.bzl", "page_name")
load("//bazel/rules/rules_score/private:docs_rst.bzl", "rst")
load("//bazel/rules/rules_score/private:label_path.bzl", "label_display", "label_path")
load("//bazel/rules/rules_score/private:maturity.bzl", "maturity_stamp")
load("//bazel/rules/rules_score/private:views.bzl", "ARCH_VIEWS")

# Suffix used by dependable_element to name the internal sphinx_module target.
DOC_TARGET_SUFFIX = "_doc"

_RULES_SCORE_URL = "https://github.com/eclipse-score/tooling/tree/main/bazel/rules/rules_score"

# Title, octicon and summary of each section of the start page.
_SECTIONS = {
    "assumed_system": ("Assumed System", "globe", "What the element expects from the system around it."),
    "software_arch": ("Software Architectural Level", "stack", "Feature requirements, architecture and safety analysis."),
    "components": ("Components", "package", "Requirements, design and tests of each component."),
    "traceability": ("Traceability", "git-branch", "LOBSTER report from requirements to tests."),
    "checklists": ("Checklists", "checklist", "Safety checklists and reviews."),
    "glossary": ("Glossary", "book", "Terms and definitions."),
}

# Icon and summary of each group of the software architecture page.
_ARCH_CARDS = {
    "feature_requirements": ("list-unordered", "What the element shall do."),
    "static": ("package", "Components and how they relate."),
    "dynamic": ("workflow", "How the components interact."),
    "public_api": ("plug", "Interfaces offered to users of the element."),
    "internal_api": ("code", "Interfaces between the components."),
    "other": ("file", "Further architecture documents."),
    "dependability_analysis": ("shield-check", "Failure modes and their root causes."),
}

def render_section_page(title, entries, maxdepth = 1):
    """Returns the page of a section listing the doc paths `entries`."""
    return rst.page(title, [rst.toctree(entries, maxdepth = maxdepth)])

def render_assumed_system(staged):
    """Returns the assumed system page, or None without anything to list.

    Args:
        staged: Result of `stage_dependable_element`.

    Returns:
        Page content or None.
    """
    items = []
    for title, icon, summary, docs in [
        ("Assumed System Requirements", "list-unordered", "What the surrounding system shall provide.", staged.assumed_system_requirements),
        ("Assumptions of Use", "alert", "Conditions the integrator has to fulfil.", staged.assumptions_of_use),
    ]:
        for doc in docs:
            name = title if len(docs) == 1 else "{}: {}".format(title, page_name(doc))
            items.append(rst.item(name, doc, icon, summary))
    return rst.page("Assumed System", [rst.overview(items)]) if items else None

def render_components(components):
    """Returns the page listing the components with the doc paths `components`."""
    return rst.page("Components", [rst.overview([rst.item(page_name(doc), doc, "package") for doc in components])])

def render_software_arch(staged):
    """Returns the software architecture pages.

    A group of several pages gets a page of its own, so the sidebar nests them.

    Args:
        staged: Result of `stage_dependable_element`.

    Returns:
        Dict from doc path to page content, empty without anything to list.
    """

    # ARCH_VIEWS order: static, dynamic, public_api, internal_api.
    groups = [("feature_requirements", "Feature Requirements", staged.feature_requirements)] + [
        (view, title, staged.architecture_by_view[view])
        for view, title in ARCH_VIEWS
    ] + [
        ("other", "Other Architectural Design", staged.architecture_other),
        ("dependability_analysis", "Dependability Analysis", staged.dependability_analysis),
    ]
    pages = {}
    items = []
    for key, title, docs in groups:
        if not docs:
            continue
        if len(docs) == 1:
            doc = docs[0]
        else:
            doc = "software_arch_" + key
            pages[doc] = rst.page(title, [rst.overview([
                rst.item(staged.design_names.get(entry) or page_name(entry), entry)
                for entry in docs
            ])])
        icon, summary = _ARCH_CARDS[key]
        items.append(rst.item(title, doc, icon, summary))
    if items:
        pages["software_arch"] = rst.page("Software Architectural Level", [rst.overview(items)])
    return pages

def _section_cards(sections):
    """Returns a card per section, linking to its page."""
    items = []
    for key, doc in sections:
        title, icon, summary = _SECTIONS[key]
        items.append(rst.item(title, doc, icon, summary))
    return rst.cards(items)

def render_index(title, sections, submodules, maturity, tooling_version):
    """Returns the index page of a dependable element.

    Args:
        title: Name of the dependable element.
        sections: (key of `_SECTIONS`, doc path) per section, in order.
        submodules: `rst.item()` per dependency, linking to its HTML.
        maturity: Maturity of the dependable element.
        tooling_version: Version of score_tooling.

    Returns:
        Page content.
    """

    # A page listed directly goes under the title of its section.
    entries = [doc if doc == key else "{} <{}>".format(_SECTIONS[key][0], doc) for key, doc in sections]
    generated_with = "Generated with `rules_score <{}>`__ version {}.".format(_RULES_SCORE_URL, rst.literal(tooling_version))
    return rst.page("Dependable element: " + title, [
        maturity_stamp(maturity),
        # `score_theme` sets the tag when its footer says this.
        rst.only("not score_footer", [[generated_with]]),
        _section_cards(sections),
        # Navigation only; the cards are what the page shows.
        rst.toctree(entries, maxdepth = None, hidden = True),
        # Only the standalone build has the HTML of the dependencies.
        rst.only("score_standalone", [rst.section("Submodules", [rst.cards(submodules)])]),
    ])

def _write_page(ctx, doc, content):
    """Writes the page with doc path `doc`; returns the file."""
    page = ctx.actions.declare_file(ctx.label.name + "/" + doc + ".rst")
    ctx.actions.write(output = page, content = content)
    return page

def _section_page(ctx, name, title, entries, maxdepth = 1):
    """Writes one section page.

    Returns:
        (name, [page file]), or (None, []) when `entries` is empty.
    """
    if not entries:
        return (None, [])
    return (name, [_write_page(ctx, name, render_section_page(title, entries, maxdepth))])

def _optional_page(ctx, name, content):
    """Returns (name, [page file]), or (None, []) when `content` is None."""
    if content == None:
        return (None, [])
    return (name, [_write_page(ctx, name, content)])

def _submodules(ctx):
    """Returns an `rst.item()` per dependable element dependency, linking to its HTML."""

    # The HTML merge of sphinx_module places each dep at its label path plus DOC_TARGET_SUFFIX.
    return [
        rst.item(
            dep.label.name,
            "{}{}/index.html".format(label_path(dep.label), DOC_TARGET_SUFFIX),
            "package",
            rst.literal(label_display(dep.label)),
            link_type = "url",
        )
        for dep in ctx.attr.deps
    ]

def generate_doc_pages(ctx, staged):
    """Writes the section pages.

    Args:
        ctx: Rule context of the dependable element index.
        staged: Result of `stage_dependable_element`.

    Returns:
        struct(files, refs_before_traceability, refs_after_traceability): the generated files and
        the sections as (key, doc path) in index order, split around the Traceability section.
    """
    files = []
    assumed_system_ref, page_files = _optional_page(ctx, "assumed_system", render_assumed_system(staged))
    files.extend(page_files)
    software_arch = render_software_arch(staged)
    software_arch_ref = "software_arch" if software_arch else None
    files.extend([_write_page(ctx, doc, content) for doc, content in software_arch.items()])

    # Component pages go straight into this toctree; an intermediate
    # components/index.rst would repeat "Components" in the sidebar navigation.
    components_ref, page_files = _optional_page(ctx, "components", render_components(staged.components) if staged.components else None)
    files.extend(page_files)
    checklists_ref, page_files = _section_page(ctx, "checklists", "Checklists", staged.checklists, maxdepth = 2)
    files.extend(page_files)

    # A single glossary needs no section page listing it.
    if len(staged.glossary) == 1:
        glossary_ref = staged.glossary[0]
    else:
        glossary_ref, page_files = _section_page(ctx, "glossary", "Glossary", staged.glossary, maxdepth = 2)
        files.extend(page_files)

    before = [("assumed_system", assumed_system_ref), ("software_arch", software_arch_ref), ("components", components_ref)]
    after = [("checklists", checklists_ref), ("glossary", glossary_ref)]
    return struct(
        files = files,
        refs_before_traceability = [(key, ref) for key, ref in before if ref],
        refs_after_traceability = [(key, ref) for key, ref in after if ref],
    )

def write_index(ctx, index_rst, pages, traceability_report):
    """Writes index.rst.

    Args:
        ctx: Rule context of the dependable element index.
        index_rst: Output file.
        pages: Result of `generate_doc_pages`.
        traceability_report: Doc path of the traceability report, or None.
    """

    # No section page in between, so "Traceability" opens the report.
    traceability = [("traceability", traceability_report)] if traceability_report else []
    sections = pages.refs_before_traceability + traceability + pages.refs_after_traceability
    ctx.actions.write(
        output = index_rst,
        content = render_index(
            ctx.attr.module_name,
            sections,
            _submodules(ctx),
            ctx.attr.maturity,
            TOOLING_VERSION,
        ),
    )
