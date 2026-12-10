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
"""Sphinx pages of a dependable element: units, components, sections and the index."""

load("@tooling_provenance//:provenance.bzl", "TOOLING_VERSION")
load("//bazel/rules/rules_score:providers.bzl", "ComponentInfo", "SphinxSourcesInfo", "UnitInfo")
load(
    "//bazel/rules/rules_score/private:de_doc_staging.bzl",
    "check_staged_path",
    "compute_relative_path",
    "create_artifact_symlink",
    "filter_doc_files",
    "find_common_directory",
    "is_document_file",
    "new_staging",
)
load("//bazel/rules/rules_score/private:de_hierarchy.bzl", "hierarchy_unit_paths")
load("//bazel/rules/rules_score/private:label_path.bzl", "label_display", "label_path")
load("//bazel/rules/rules_score/private:views.bzl", "ARCH_VIEWS")

# Suffix used by dependable_element to name the internal sphinx_module target.
DOC_TARGET_SUFFIX = "_doc"

_UNIT_DESIGN_SECTION_TEMPLATE = """Unit Design
-----------

{design_includes}"""

_IMPLEMENTATION_SECTION_TEMPLATE = """Implementation
--------------

This {entity_type} is implemented by the following targets:

{implementation_list}"""

_TESTS_SECTION_TEMPLATE = """Tests
-----

This {entity_type} is verified by the following test targets:

{test_list}"""

_COMPONENT_REQUIREMENTS_SECTION_TEMPLATE = """Component Requirements
----------------------

.. toctree::
   :maxdepth: 2

{requirements_refs}"""

_COMPONENT_UNITS_SECTION_TEMPLATE = """Units
-----

.. toctree::
   :maxdepth: 3

{unit_toctree_refs}"""

_UNIT_TEMPLATE = """

{title}
{underline}

{design_section}{implementation_section}{tests_section}"""

_COMPONENT_TEMPLATE = """

{title}
{underline}

{requirements_section}{units_section}"""

def label_title(label):
    """Returns `label` as an RST inline literal, so a trailing `_` or `*` stays plain text."""
    return "``" + label_display(label) + "``"

def section_page(ctx, name, title, entries, maxdepth = 1):
    """Declares and expands one section page.

    Args:
        ctx: Rule context of the dependable element index.
        name: File stem of the page, also its toctree reference.
        title: Page heading.
        entries: Toctree entries; no page is generated when empty.
        maxdepth: Toctree depth.

    Returns:
        (name, [page file]), or (None, []) when `entries` is empty.
    """
    if not entries:
        return (None, [])
    page = ctx.actions.declare_file(ctx.label.name + "/" + name + ".rst")
    ctx.actions.expand_template(
        template = ctx.file.section_template,
        output = page,
        substitutions = {
            "{title}": title,
            "{underline}": "-" * len(title),
            "{maxdepth}": str(maxdepth),
            "{entries}": "\n   ".join(entries),
        },
    )
    return (name, [page])

def _toctree(refs, maxdepth = 1):
    return [
        ".. toctree::",
        "   :maxdepth: {}".format(maxdepth),
        "",
        "   " + "\n   ".join(refs),
        "",
    ]

def _software_arch_page(ctx, staged):
    """Writes software_arch.rst with a subsection per category; returns (name, [page]) or (None, [])."""
    feature_req_refs = staged.feature_requirements
    refs_by_view = staged.architecture_by_view
    unclassified_refs = staged.architecture_other
    dependability_refs = staged.dependability_analysis
    has_categories = bool(feature_req_refs or any(refs_by_view.values()))

    if not has_categories and not unclassified_refs and not dependability_refs:
        return (None, [])

    title = "Software Architectural Level"
    lines = [title, "-" * len(title), ""]

    if has_categories:
        if feature_req_refs:
            lines.extend(_toctree(feature_req_refs))

        # ARCH_VIEWS order: static, dynamic, public_api, internal_api.
        for view_name, view_title in ARCH_VIEWS:
            view_refs = refs_by_view[view_name]
            if view_refs:
                lines.extend([view_title, "~" * len(view_title), ""] + _toctree(view_refs))

        if unclassified_refs:
            other_title = "Other Architectural Design"
            lines.extend([other_title, "~" * len(other_title), ""] + _toctree(unclassified_refs))
        if dependability_refs:
            analysis_title = "Dependability Analysis"
            lines.extend([analysis_title, "~" * len(analysis_title), ""] + _toctree(dependability_refs))
    else:
        lines.extend(_toctree(unclassified_refs + dependability_refs))

    page = ctx.actions.declare_file(ctx.label.name + "/software_arch.rst")
    ctx.actions.write(output = page, content = "\n".join(lines))
    return ("software_arch", [page])

def deps_links(ctx):
    """Returns an RST bullet list linking the HTML of each dependable element dependency."""

    # The HTML merge of sphinx_module places each dep at its label path plus DOC_TARGET_SUFFIX.
    return "\n".join([
        "* `{} <{}{}/index.html>`_".format(
            label_display(dep.label),
            label_path(dep.label),
            DOC_TARGET_SUFFIX,
        )
        for dep in ctx.attr.deps
    ])

def _generate_unit_doc(ctx, unit_target, unit_path):
    """Writes the RST page of one unit; returns (rst_file, staged design files)."""
    unit_info = unit_target[UnitInfo]

    # Per-unit directory: same-named files of different units can't collide.
    unit_dir = "units/" + unit_path
    unit_rst = ctx.actions.declare_file(ctx.label.name + "/" + unit_dir + "/index.rst")

    design_files = []
    design_include_lines = []
    staging = new_staging()
    if unit_info.unit_design:
        doc_files = filter_doc_files(unit_info.unit_design.to_list())

        if doc_files:
            common_dir = find_common_directory(doc_files)

            for f in doc_files:
                if is_document_file(f):
                    # ".inc" keeps Sphinx from building the fragment as a page of its own.
                    staged_path = compute_relative_path(f, common_dir) + ".inc"
                else:
                    # Included fragments resolve .. uml:: and .. image:: paths
                    # against the unit page, so assets are staged beside it.
                    staged_path = f.basename

                if check_staged_path(staging, unit_dir + "/" + staged_path, f.short_path):
                    continue
                design_files.append(create_artifact_symlink(ctx, unit_dir, f, staged_path))

                if is_document_file(f):
                    design_include_lines.append(".. include:: " + staged_path)
                    if f.extension == "md":
                        design_include_lines.append("   :parser: myst_parser.sphinx_")
                    design_include_lines.append("")

    if staging.errors:
        fail("unit {}: {}".format(unit_target.label, "; ".join(staging.errors)))

    impl_labels = unit_info.implementation.to_list() if unit_info.implementation else []
    test_paths = [test.short_path for test in unit_info.tests.to_list()] if unit_info.tests else []

    title = label_title(unit_target.label)

    design_section = ""
    if design_include_lines:
        design_section = "\n" + _UNIT_DESIGN_SECTION_TEMPLATE.format(
            design_includes = "\n".join(design_include_lines),
        ) + "\n"

    implementation_section = ""
    if impl_labels:
        implementation_section = "\n" + _IMPLEMENTATION_SECTION_TEMPLATE.format(
            entity_type = "unit",
            implementation_list = "\n".join(["- " + label_title(impl.label) for impl in impl_labels]),
        ) + "\n"

    tests_section = ""
    if test_paths:
        tests_section = "\n" + _TESTS_SECTION_TEMPLATE.format(
            entity_type = "unit",
            test_list = "\n".join(["- ``" + path + "``" for path in test_paths]),
        ) + "\n"

    ctx.actions.write(
        output = unit_rst,
        content = _UNIT_TEMPLATE.format(
            title = title,
            underline = "=" * len(title),
            design_section = design_section,
            implementation_section = implementation_section,
            tests_section = tests_section,
        ),
    )
    return (unit_rst, design_files)

def _generate_component_doc(ctx, comp_target, comp_path, unit_paths):
    """Writes the RST page of one component; returns (rst_file, staged requirement files)."""
    comp_dir = "components/" + comp_path
    comp_rst = ctx.actions.declare_file(ctx.label.name + "/" + comp_dir + "/index.rst")

    # ComponentInfo.requirements holds only lobster traceability files; the Sphinx
    # documents are carried by SphinxSourcesInfo.
    req_files = []
    req_refs = []
    if SphinxSourcesInfo in comp_target:
        doc_files = filter_doc_files(comp_target[SphinxSourcesInfo].srcs.to_list())
        common_dir = find_common_directory(doc_files)
        for f in doc_files:
            relative_path = compute_relative_path(f, common_dir)
            req_files.append(create_artifact_symlink(ctx, comp_dir + "/requirements", f, relative_path))
            if is_document_file(f):
                doc_ref = ("requirements/" + relative_path).removesuffix(".rst").removesuffix(".md")
                req_refs.append("   " + doc_ref)

    title = label_title(comp_target.label)

    requirements_section = ""
    if req_refs:
        requirements_section = "\n" + _COMPONENT_REQUIREMENTS_SECTION_TEMPLATE.format(
            requirements_refs = "\n".join(req_refs),
        ) + "\n"

    units_section = ""
    if unit_paths:
        # Relative: an absolute "/units/..." would resolve against the root of
        # whatever Sphinx tree embeds this page.
        to_srcdir = "../" * (comp_path.count("/") + 2)
        units_section = "\n" + _COMPONENT_UNITS_SECTION_TEMPLATE.format(
            unit_toctree_refs = "\n".join(["   " + to_srcdir + "units/" + path + "/index" for path in unit_paths]),
        ) + "\n"

    ctx.actions.write(
        output = comp_rst,
        content = _COMPONENT_TEMPLATE.format(
            title = title,
            underline = "=" * len(title),
            requirements_section = requirements_section,
            units_section = units_section,
        ),
    )
    return (comp_rst, req_files)

def generate_doc_pages(ctx, staged, hierarchy):
    """Writes the unit, component and section pages (all but Traceability).

    Args:
        ctx: Rule context of the dependable element index.
        staged: Result of `stage_dependable_element`.
        hierarchy: Result of `walk_hierarchy`.

    Returns:
        struct(files, refs_before_traceability, refs_after_traceability): the generated files and
        the section page names in index order, split around the Traceability section.
    """
    files = []
    for unit_path, unit_target in hierarchy.units.items():
        unit_rst, unit_files = _generate_unit_doc(ctx, unit_target, unit_path)
        files.append(unit_rst)
        files.extend(unit_files)

    # Component pages go straight into the outer toctree; an intermediate
    # components/index.rst would repeat "Components" in the sidebar navigation.
    component_entries = []
    for comp_target in hierarchy.components:
        if ComponentInfo not in comp_target:
            continue
        comp_path = label_path(comp_target.label)
        unit_paths = hierarchy_unit_paths(comp_target)
        comp_rst, comp_files = _generate_component_doc(ctx, comp_target, comp_path, unit_paths)
        files.append(comp_rst)
        files.extend(comp_files)
        component_entries.append("components/" + comp_path + "/index")

    assumed_system_ref, page_files = section_page(
        ctx,
        "assumed_system",
        "Assumed System",
        staged.assumed_system_requirements + staged.assumptions_of_use,
    )
    files.extend(page_files)
    software_arch_ref, page_files = _software_arch_page(ctx, staged)
    files.extend(page_files)
    components_ref, page_files = section_page(ctx, "components", "Components", component_entries)
    files.extend(page_files)
    checklists_ref, page_files = section_page(ctx, "checklists", "Checklists", staged.checklists, maxdepth = 2)
    files.extend(page_files)
    glossary_ref, page_files = section_page(ctx, "glossary", "Glossary", staged.glossary, maxdepth = 2)
    files.extend(page_files)

    return struct(
        files = files,
        refs_before_traceability = [ref for ref in [assumed_system_ref, software_arch_ref, components_ref] if ref],
        refs_after_traceability = [ref for ref in [checklists_ref, glossary_ref] if ref],
    )

def render_index(ctx, index_rst, pages, traceability_entries):
    """Writes the Traceability section page and renders index.rst.

    Args:
        ctx: Rule context of the dependable element index.
        index_rst: Declared index.rst output.
        pages: Result of `generate_doc_pages`.
        traceability_entries: Toctree entries of the Traceability section; empty omits the section.

    Returns:
        List with the Traceability page file, empty when it is omitted.
    """
    traceability_ref, files = section_page(ctx, "traceability", "Traceability", traceability_entries)
    section_refs = pages.refs_before_traceability + ([traceability_ref] if traceability_ref else []) + pages.refs_after_traceability
    title = ctx.attr.module_name
    ctx.actions.expand_template(
        template = ctx.file.template,
        output = index_rst,
        substitutions = {
            "{title}": title,
            "{underline}": "=" * len(title),
            "{sections}": "\n   ".join(section_refs),
            "{submodules}": deps_links(ctx),
            "{tooling_version}": TOOLING_VERSION,
        },
    )
    return files
