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
Dependable Element build rules for S-CORE projects.

This module provides macros and rules for defining dependable elements (Safety
Elements out of Context - SEooC) following S-CORE process guidelines. A dependable
element is a safety-critical component with comprehensive documentation including
assumptions of use, requirements, design, and safety analysis.
"""

load(
    "@lobster//:lobster.bzl",
    "LobsterProvider",
)
load("@rules_python//sphinxdocs:sphinx_docs_library.bzl", "sphinx_docs_library")

# buildifier: disable=bzl-visibility
load("@rules_python//sphinxdocs/private:sphinx_docs_library_info.bzl", "SphinxDocsLibraryInfo")
load("@tooling_provenance//:provenance.bzl", "TOOLING_VERSION")
load(
    "//bazel/rules/rules_score:providers.bzl",
    "ArchitecturalDesignInfo",
    "AssumedSystemRequirementsInfo",
    "AssumptionsOfUseInfo",
    "CertifiedScope",
    "ComponentInfo",
    "ComponentTestCaseCoverageInfo",
    "DependabilityAnalysisInfo",
    "DependableElementInfo",
    "DependableElementLobsterInfo",
    "FeatureRequirementsInfo",
    "ForwardedAoUInfo",
    "SphinxIndexFileInfo",
    "SphinxModuleInfo",
    "SphinxNeedsInfo",
    "SphinxSourcesInfo",
    "UnitInfo",
)
load(
    "//bazel/rules/rules_score/private:architecture_aspect.bzl",
    "CurrentArchitectureProviderInfo",
    "collect_current_architecture_aspect",
)
load("//bazel/rules/rules_score/private:collect.bzl", "merge_file_lists_by_name", "unique_by_label")
load("//bazel/rules/rules_score/private:coverage_lock.bzl", "coverage_env", "requirement_manifest", "test_spec_manifest")
load("//bazel/rules/rules_score/private:de_checks.bzl", "INTEGRITY_LEVELS", "structural_findings")
load(
    "//bazel/rules/rules_score/private:de_doc_staging.bzl",
    "check_staged_path",
    "compute_relative_path",
    "create_artifact_symlink",
    "fail_on_staging_errors",
    "filter_doc_files",
    "find_common_directory",
    "is_document_file",
    "new_staging",
    "stage_architectural_design",
    "stage_artifact_files",
    "stage_artifact_type",
)
load("//bazel/rules/rules_score/private:de_traceability.bzl", "TRACEABILITY_RST_DIR", "build_de_traceability_report")
load("//bazel/rules/rules_score/private:label_path.bzl", "label_display", _label_path = "label_path")
load(
    "//bazel/rules/rules_score/private:lobster_config.bzl",
    "MERGE_LOBSTER_ITEMS_ATTR",
    "check_unique_test_labels",
    "merge_lobster_files",
    "unique_test_reports",
)
load("//bazel/rules/rules_score/private:lobster_report.bzl", "LOBSTER_CI_ATTR", "LOBSTER_REPORT_SUBRULES", "build_gtest_lobster")
load("//bazel/rules/rules_score/private:maturity.bzl", "is_development", "maturity_attr", "tool_flag")
load("//bazel/rules/rules_score/private:requirement_sources.bzl", "collect_requirement_sources", "collect_trlc_files")
load("//bazel/rules/rules_score/private:sphinx_module.bzl", "sphinx_module")
load("//bazel/rules/rules_score/private:tags.bzl", "rules_score_tags")
load("//bazel/rules/rules_score/private:validation.bzl", "PROFILES", "VALIDATION_ATTRS", "VALIDATION_TEST_ATTRS", "validation_step")
load("//bazel/rules/rules_score/private:verbosity.bzl", "VERBOSITY_ATTR", "get_log_level")
load("//bazel/rules/rules_score/private:verdict.bzl", "lobster_ci_step", "verdict_test")
load("//bazel/rules/rules_score/private:views.bzl", "ARCH_VIEWS")

# ============================================================================
# Template Constants
# ============================================================================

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

{requirements_section}{units_section}{implementation_section}{tests_section}"""

# Suffix used by dependable_element to name the internal sphinx_module target.
_DOC_TARGET_SUFFIX = "_doc"

# ============================================================================
# Helper Functions for Documentation Generation
# ============================================================================

def _label_title(label):
    """Return `label` as an RST inline literal, so a trailing `_` or `*` stays plain text."""
    return "``" + label_display(label) + "``"

def _generate_software_arch_page(
        ctx,
        feature_req_refs,
        refs_by_view,
        unclassified_refs,
        dependability_refs,
        output_files):
    """Generate software_arch.rst page with section subheadings when categorized entries exist."""
    has_categories = bool(
        feature_req_refs or any(refs_by_view.values()),
    )

    if not has_categories and not unclassified_refs and not dependability_refs:
        return None

    title = "Software Architectural Level"
    underline = "-" * len(title)
    lines = [title, underline, ""]

    if has_categories:
        if feature_req_refs:
            lines.extend([
                ".. toctree::",
                "   :maxdepth: 1",
                "",
                "   " + "\n   ".join(feature_req_refs),
                "",
            ])

        # Iterated in ARCH_VIEWS' static/dynamic/public_api/internal_api order
        # so each view gets its own subsection when it has at least one ref
        # (normally just its one root index entry).
        for view_name, view_title in ARCH_VIEWS:
            view_refs = refs_by_view[view_name]
            if not view_refs:
                continue
            lines.extend([
                view_title,
                "~" * len(view_title),
                "",
                ".. toctree::",
                "   :maxdepth: 1",
                "",
                "   " + "\n   ".join(view_refs),
                "",
            ])

        if unclassified_refs:
            lines.extend([
                "Other Architectural Design",
                "~~~~~~~~~~~~~~~~~~~~~~~~~~",
                "",
                ".. toctree::",
                "   :maxdepth: 1",
                "",
                "   " + "\n   ".join(unclassified_refs),
                "",
            ])
        if dependability_refs:
            lines.extend([
                "Dependability Analysis",
                "~~~~~~~~~~~~~~~~~~~~~~",
                "",
                ".. toctree::",
                "   :maxdepth: 1",
                "",
                "   " + "\n   ".join(dependability_refs),
                "",
            ])
    else:
        all_entries = unclassified_refs + dependability_refs
        lines.extend([
            ".. toctree::",
            "   :maxdepth: 1",
            "",
            "   " + "\n   ".join(all_entries),
            "",
        ])

    page = ctx.actions.declare_file(ctx.label.name + "/software_arch.rst")
    ctx.actions.write(
        output = page,
        content = "\n".join(lines),
    )
    output_files.append(page)
    return "software_arch"

def _process_deps(ctx):
    """Process deps to generate references to submodule documentation.

    The HTML merger in sphinx_module will copy the HTML directories from deps.
    We generate RST bullet list with links to those HTML directories.

    Args:
        ctx: Rule context

    Returns:
        String containing RST-formatted bullet list of links
    """
    if not ctx.attr.deps:
        return ""

    # Generate RST bullet list with links to submodule HTML
    links = []
    for dep in ctx.attr.deps:
        # The merge step places each dep's HTML at the label path of its
        # sphinx_module target, i.e. _label_path(dep.label) + _DOC_TARGET_SUFFIX
        # for dependable_element deps.
        links.append(
            "* `{} <{}{}{}>`_".format(
                label_display(dep.label),
                _label_path(dep.label),
                _DOC_TARGET_SUFFIX,
                "/index.html",
            ),
        )

    return "\n".join(links)

def _add_unit(units, unit_target):
    """Add `unit_target` to `units` by doc path; fail if another unit owns that path."""
    unit_path = _label_path(unit_target.label)
    existing = units.get(unit_path)
    if existing != None and existing.label != unit_target.label:
        fail("units {} and {} share the doc path '{}'; rename one of them".format(
            existing.label,
            unit_target.label,
            unit_path,
        ))
    units[unit_path] = unit_target

def _collect_units_recursive(components, visited_units = None):
    """Iteratively collect all units from components, handling nested components.

    Uses a stack-based approach to avoid Starlark recursion limitations.

    Args:
        components: List of component targets
        visited_units: Dict of unit doc paths already visited (for deduplication)

    Returns:
        Dict mapping unit doc paths (see _label_path) to unit targets
    """
    if visited_units == None:
        visited_units = {}

    # Process components iteratively using a work queue approach
    # Since Starlark doesn't support while loops, we use a for loop with a large enough range
    # and track our own index
    to_process = [] + components

    for _ in range(1000):  # Max depth to prevent infinite loops
        if not to_process:
            break
        comp_target = to_process.pop(0)

        # Check if this is a component with ComponentInfo
        if ComponentInfo in comp_target:
            comp_info = comp_target[ComponentInfo]

            # Process nested components
            nested_components = comp_info.components.to_list()
            for nested in nested_components:
                # Check if nested item is a unit or component
                if UnitInfo in nested:
                    _add_unit(visited_units, nested)
                elif ComponentInfo in nested:
                    # Add nested component to queue for processing
                    to_process.append(nested)

    return visited_units

def _enqueue_components(collected, pending, candidates):
    for candidate in candidates:
        label = str(candidate.label)
        if ComponentInfo in candidate and label not in collected:
            collected[label] = candidate
            pending.append(candidate)

def _collect_components_recursive(components):
    """Return all nested component targets, deduplicated by label."""
    collected = {}
    pending = []
    _enqueue_components(collected, pending, components)
    for _ in range(1000):
        if not pending:
            return collected.values()
        component = pending.pop(0)
        _enqueue_components(collected, pending, component[ComponentInfo].components.to_list())
    fail("component hierarchy exceeds 1000 components")

def _generate_unit_doc(ctx, unit_target, unit_path):
    """Generate RST documentation for a single unit.

    Args:
        ctx: Rule context
        unit_target: The unit target
        unit_path: Doc path of the unit (see _label_path)

    Returns:
        Tuple of (rst_file, list_of_output_files)
    """
    unit_info = unit_target[UnitInfo]

    # Per-unit directory: same-named files of different units can't collide.
    unit_dir = "units/" + unit_path
    unit_rst = ctx.actions.declare_file(ctx.label.name + "/" + unit_dir + "/index.rst")

    # Collect design files - unit_design depset contains File objects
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

    # Collect implementation target names
    impl_names = []
    if unit_info.implementation:
        for impl in unit_info.implementation.to_list():
            impl_names.append(impl.label)

    # Collect test target names
    test_names = []
    if unit_info.tests:
        for test in unit_info.tests.to_list():
            test_names.append(test.short_path)

    # Generate RST content using template
    title = _label_title(unit_target.label)
    underline = "=" * len(title)

    # Generate sections from template constants
    design_section = ""
    if design_include_lines:
        design_section = "\n" + _UNIT_DESIGN_SECTION_TEMPLATE.format(
            design_includes = "\n".join(design_include_lines),
        ) + "\n"

    implementation_section = ""
    if impl_names:
        impl_list = "\n".join(["- " + _label_title(impl) for impl in impl_names])
        implementation_section = "\n" + _IMPLEMENTATION_SECTION_TEMPLATE.format(
            entity_type = "unit",
            implementation_list = impl_list,
        ) + "\n"

    tests_section = ""
    if test_names:
        test_list = "\n".join(["- ``" + str(test) + "``" for test in test_names])
        tests_section = "\n" + _TESTS_SECTION_TEMPLATE.format(
            entity_type = "unit",
            test_list = test_list,
        ) + "\n"

    # Generate unit RST content from template constant
    unit_content = _UNIT_TEMPLATE.format(
        title = title,
        underline = underline,
        design_section = design_section,
        implementation_section = implementation_section,
        tests_section = tests_section,
    )

    ctx.actions.write(
        output = unit_rst,
        content = unit_content,
    )

    return (unit_rst, design_files)

def _generate_component_doc(ctx, comp_target, comp_path, unit_paths):
    """Generate RST documentation for a single component.

    Args:
        ctx: Rule context
        comp_target: The component target
        comp_path: Doc path of the component (see _label_path)
        unit_paths: List of unit doc paths that belong to this component

    Returns:
        Tuple of (rst_file, list_of_output_files)
    """

    # Create RST file for this component
    comp_dir = "components/" + comp_path
    comp_rst = ctx.actions.declare_file(ctx.label.name + "/" + comp_dir + "/index.rst")

    # Collect requirements files from SphinxSourcesInfo (ComponentInfo.requirements holds
    # only lobster traceability files; Sphinx docs are carried via SphinxSourcesInfo)
    req_files = []
    req_refs = []
    if SphinxSourcesInfo in comp_target:
        doc_files = filter_doc_files(comp_target[SphinxSourcesInfo].srcs.to_list())

        if doc_files:
            # Find common directory
            common_dir = find_common_directory(doc_files)

            for f in doc_files:
                relative_path = compute_relative_path(f, common_dir)
                output_file = create_artifact_symlink(
                    ctx,
                    comp_dir + "/requirements",
                    f,
                    relative_path,
                )
                req_files.append(output_file)

                if is_document_file(f):
                    doc_path = "requirements/" + relative_path
                    doc_ref = doc_path.removesuffix(".rst").removesuffix(".md")
                    req_refs.append("   " + doc_ref)

    # Generate RST content using template
    title = _label_title(comp_target.label)
    underline = "=" * len(title)

    # Generate sections from template constants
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
        unit_toctree_refs = "\n".join(["   " + to_srcdir + "units/" + path + "/index" for path in unit_paths])
        units_section = "\n" + _COMPONENT_UNITS_SECTION_TEMPLATE.format(
            unit_toctree_refs = unit_toctree_refs,
        ) + "\n"

    tests_section = ""

    # Generate component RST content from template constant
    component_content = _COMPONENT_TEMPLATE.format(
        title = title,
        underline = underline,
        requirements_section = requirements_section,
        units_section = units_section,
        implementation_section = "",
        tests_section = tests_section,
    )

    ctx.actions.write(
        output = comp_rst,
        content = component_content,
    )

    return (comp_rst, req_files)

# ============================================================================
# Architecture Verification Helper Function
# ============================================================================

def _collect_architecture_components(ctx):
    """Collect all architecture component entries for the dependable element.

    Gathers component/unit info from the collect_current_architecture_aspect on components and
    adds a top-level entry for the dependable element itself.

    Args:
        ctx: Rule context

    Returns:
        Dict mapping label strings to architecture entries, including the dependable element
    """

    # Collect architecture info from aspect on components
    all_components = {}
    for comp in ctx.attr.components:
        if CurrentArchitectureProviderInfo in comp:
            info = comp[CurrentArchitectureProviderInfo]
            all_components.update(info.components)

    # Build the top-level entry for the dependable element itself
    de_components = []
    for comp in ctx.attr.components:
        if ComponentInfo in comp:
            de_components.append({"label": str(comp.label), "design_name": comp[ComponentInfo].design_name})

    de_entry = {"design_name": ctx.attr.module_name}
    if de_components:
        de_entry["components"] = de_components

    de_label = str(ctx.label.same_package_label(ctx.attr.module_name))
    all_components[de_label] = de_entry

    return all_components

# Test-only access to the collector for architecture label-key regression tests.
dependable_element_test_helpers = struct(
    collect_architecture_components = _collect_architecture_components,
)

_DependableElementVerdictInputsInfo = provider(
    doc = "Inputs of the dependable-element verdict test, built by `<name>_index`.",
    fields = {
        "validation_inputs": "validation_inputs.json File with runfiles-relative paths.",
        "validation_files": "List of Files referenced by validation_inputs.",
        "structural_findings": "structural_findings.txt File: one certified scope, integrity level or maturity finding per line; empty if none.",
        "trlc_files": "Depset of TRLC files of all requirement levels for the plugin checks.",
        "traceability_report": "Scoped LOBSTER report JSON, or None without traceability inputs.",
        "coverage_checks": "List of Files produced by the test case coverage lock checks; a drifted lock fails them.",
    },
)

def _validation_input_bundle(arch_json, diagram_fbs, link_diagrams, path = lambda f: f.path):
    return {
        "architecture": path(arch_json),
        "component_diagrams": [path(f) for f in diagram_fbs.static],
        "link_diagrams": [path(f) for f in link_diagrams],
        "sequence_diagrams": [path(f) for f in diagram_fbs.dynamic],
    }

def _write_validation_inputs(ctx, arch_json, diagram_fbs):
    """Writes the runfiles-relative validation inputs of the verdict test."""
    validation_inputs = ctx.actions.declare_file(ctx.label.name + "/validation_inputs.json")
    ctx.actions.write(
        output = validation_inputs,
        content = json.encode_indent(
            _validation_input_bundle(
                arch_json,
                diagram_fbs,
                [],
                path = lambda f: f.short_path,
            ),
            indent = "  ",
        ),
    )
    return validation_inputs

def _write_structural_findings(ctx, findings):
    structural_findings_file = ctx.actions.declare_file(ctx.label.name + "/structural_findings.txt")
    ctx.actions.write(
        output = structural_findings_file,
        content = "".join([finding + "\n" for finding in findings]),
    )
    return structural_findings_file

def _collect_diagram_fbs(ctx, units):
    """Diagram FlatBuffers: `static`/`dynamic` views, other diagrams in `links`."""
    static = []
    dynamic = []
    links = []
    for ad in ctx.attr.architectural_design:
        if ArchitecturalDesignInfo in ad:
            info = ad[ArchitecturalDesignInfo]
            static.extend(info.static.to_list())
            dynamic.extend(info.dynamic.to_list())
            links.extend(info.public_api.to_list())
            links.extend(info.internal_api.to_list())
    for unit_target in units.values():
        info = unit_target[UnitInfo]
        links.extend(info.unit_design_static_fbs.to_list())
        links.extend(info.unit_design_dynamic_fbs.to_list())
    return struct(static = static, dynamic = dynamic, links = links)

def _run_diagram_links(ctx, arch_json, diagram_fbs):
    """Write diagram_links.json; findings are reported by the verdict test."""
    prefix = ctx.label.name + "/diagram_links"
    links_inputs = ctx.actions.declare_file(prefix + "_inputs.json")
    links_json = ctx.actions.declare_file(prefix + ".json")
    ctx.actions.write(
        output = links_inputs,
        content = json.encode_indent(
            _validation_input_bundle(arch_json, diagram_fbs, diagram_fbs.links),
            indent = "  ",
        ),
    )

    args = ctx.actions.args()
    args.add("--profile", PROFILES.DEPENDABLE_ELEMENT)
    args.add("--inputs", links_inputs)
    args.add("--log-level", get_log_level(ctx))
    args.add("--links-output", links_json)
    args.add("--links-only")

    ctx.actions.run(
        inputs = [links_inputs, arch_json] + diagram_fbs.static + diagram_fbs.dynamic + diagram_fbs.links,
        outputs = [links_json],
        executable = ctx.executable._validation_cli,
        arguments = [args],
        progress_message = "Computing diagram links: {}".format(ctx.label.name),
        mnemonic = "DiagramLinks",
    )
    return links_json

def _collect_all_trlc_files(ctx):
    """TRLC files of all requirement levels, checked together by the TRLC plugin checks."""
    trlc_files = collect_trlc_files(ctx.attr.requirements)
    for comp_target in ctx.attr.components:
        if ComponentInfo in comp_target:
            trlc_files.append(comp_target[ComponentInfo].requirements_trlc)
    return depset(transitive = trlc_files)

# ============================================================================
# Index Generation Rule Implementation
# ============================================================================

def _own_aou_targets(ctx):
    """AoU targets this element owns: the measures of its safety analyses, deduplicated by label."""
    targets = []
    for da_target in ctx.attr.dependability_analysis:
        if DependabilityAnalysisInfo not in da_target:
            continue
        targets.extend(da_target[DependabilityAnalysisInfo].aou_targets)
    return unique_by_label(targets)

def _dependable_element_index_impl(ctx):
    """Generate index.rst file with references to all dependable element artifacts.

    This rule creates a Sphinx index.rst file that includes references to all
    the documentation artifacts for the dependable element.

    Args:
        ctx: Rule context

    Returns:
        DefaultInfo provider with generated index.rst file
    """

    for comp_target in ctx.attr.components:
        if ComponentInfo not in comp_target:
            fail("dependable_element {}: {} is a unit; wrap it in a component".format(
                ctx.label.same_package_label(ctx.attr.module_name),
                comp_target.label,
            ))

    # =========================================================================
    # Sphinx Documentation: process artifact files and generate RST pages
    # =========================================================================

    # Declare output index file
    index_rst = ctx.actions.declare_file(ctx.label.name + "/index.rst")
    output_files = [index_rst]

    # Two labels staging to the same relative path fail with a message naming both.
    staging = new_staging()

    # Each well-known artifact type is staged into symlinked output files and
    # toctree references for the index template.
    artifact_types = [
        "dependability_analysis",
        "checklists",
        "glossary",
    ]

    artifacts_by_type = {}
    for artifact_name in artifact_types:
        files, refs = stage_artifact_type(ctx, artifact_name, staging)
        output_files.extend(files)
        artifacts_by_type[artifact_name] = refs

    # Own AoUs are the safety analyses' measures, namespaced like every other
    # artifact type under each target's own <repo>/<package>/<name>.
    own_aou_refs = []
    for aou_target in _own_aou_targets(ctx):
        label_files, label_refs = stage_artifact_files(
            ctx,
            "assumptions_of_use",
            aou_target,
            staging,
            path_prefix = _label_path(aou_target.label) + "/",
        )
        output_files.extend(label_files)
        own_aou_refs.extend(label_refs)

    arch_refs_by_view = {view_name: [] for view_name, _ in ARCH_VIEWS}
    arch_unclassified_refs = []

    # Every architectural_design label is staged under its own label path, so
    # the staged layout keeps its shape however many labels are attached.
    for ad_target in ctx.attr.architectural_design:
        ad_files, view_refs, u_refs = stage_architectural_design(
            ctx,
            ad_target,
            staging,
            path_prefix = _label_path(ad_target.label) + "/",
        )
        output_files.extend(ad_files)
        for view_name, refs in view_refs.items():
            arch_refs_by_view[view_name].extend(refs)
        arch_unclassified_refs.extend(u_refs)

    # Feature requirements and assumed system requirements are namespaced under
    # each label's own path, like every other artifact type.
    feature_req_refs = []
    for req_target in ctx.attr.requirements:
        if FeatureRequirementsInfo in req_target:
            label_files, label_refs = stage_artifact_files(
                ctx,
                "feature_requirements",
                req_target,
                staging,
                path_prefix = _label_path(req_target.label) + "/",
            )
            output_files.extend(label_files)
            feature_req_refs.extend(label_refs)

    assumed_system_req_refs = []
    for req_target in ctx.attr.requirements:
        if AssumedSystemRequirementsInfo in req_target:
            label_files, label_refs = stage_artifact_files(
                ctx,
                "assumed_system_requirements",
                req_target,
                staging,
                path_prefix = _label_path(req_target.label) + "/",
            )
            output_files.extend(label_files)
            assumed_system_req_refs.extend(label_refs)

    fail_on_staging_errors(ctx, staging)

    # Collect all units recursively from components
    all_units = _collect_units_recursive(ctx.attr.components)

    # Generate a dedicated RST page for each unit. Unit pages are referenced
    # via toctree from the component RST page (see _generate_component_doc).
    for unit_path, unit_target in all_units.items():
        unit_rst, unit_files = _generate_unit_doc(ctx, unit_target, unit_path)
        output_files.append(unit_rst)
        output_files.extend(unit_files)

    # Generate a dedicated RST page for each component and collect certification
    # metadata (certified scopes, dependent labels) for later validation.
    component_refs = []
    collected_certified_scopes = []
    collected_dependent_labels = []
    for comp_target in ctx.attr.components:
        if ComponentInfo in comp_target:
            comp_info = comp_target[ComponentInfo]
            comp_path = _label_path(comp_target.label)

            # Collect unit doc paths for this component's RST page
            comp_unit_paths = []
            for nested in comp_info.components.to_list():
                if UnitInfo in nested:
                    comp_unit_paths.append(_label_path(nested.label))
                elif ComponentInfo in nested:
                    # For nested components, collect their units recursively
                    nested_units = _collect_units_recursive([nested])
                    comp_unit_paths.extend(nested_units.keys())

            comp_rst, comp_files = _generate_component_doc(ctx, comp_target, comp_path, comp_unit_paths)
            output_files.append(comp_rst)
            output_files.extend(comp_files)
            component_refs.append(comp_path)

            if comp_info.dependent_labels:
                collected_dependent_labels.append(comp_info.dependent_labels)
        if CertifiedScope in comp_target:
            collected_certified_scopes.append(comp_target[CertifiedScope].transitive_scopes)

    # Collect CertifiedScope from processed_deps as well (other dependable elements)
    for dep in ctx.attr.processed_deps:
        if CertifiedScope in dep:
            collected_certified_scopes.append(dep[CertifiedScope].transitive_scopes)

    # Reference component pages directly in the outer toctree, avoiding an
    # intermediate components/index.rst that would repeat "Components" in the
    # Sphinx sidebar navigation.
    component_entries = ["components/" + path + "/index" for path in component_refs]

    # Generate submodule links for the index page
    deps_links = _process_deps(ctx)

    # Generate one section page per top-level group so each becomes a proper
    # clickable sidebar entry.  Each block is explicit and independently controlled.
    # Note: the "Traceability" section page is built later, after the lobster
    # traceability block below determines whether traceability_report/index.rst
    # actually gets generated (see the `_section_page("traceability", ...)` call
    # near the end of this function).

    def _section_page(name, title, entries, maxdepth = 1):
        """Declare + expand one section page; return filename or None when empty."""
        if not entries:
            return None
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
        output_files.append(page)
        return name

    assumed_system_ref = _section_page(
        "assumed_system",
        "Assumed System",
        assumed_system_req_refs + own_aou_refs,
    )
    software_arch_ref = _generate_software_arch_page(
        ctx,
        feature_req_refs = feature_req_refs,
        refs_by_view = arch_refs_by_view,
        unclassified_refs = arch_unclassified_refs,
        dependability_refs = artifacts_by_type["dependability_analysis"],
        output_files = output_files,
    )
    components_ref = _section_page(
        "components",
        "Components",
        component_entries,
    )
    checklists_ref = _section_page(
        "checklists",
        "Checklists",
        artifacts_by_type["checklists"],
        maxdepth = 2,
    )
    glossary_ref = _section_page(
        "glossary",
        "Glossary",
        artifacts_by_type["glossary"],
        maxdepth = 2,
    )

    # =========================================================================
    # Architecture evidence: current-architecture JSON and verdict test inputs
    # =========================================================================

    # Collect the current architecture from all components (via aspect) and
    # write it as JSON consumed by the architecture verifier tool.
    architecture_components = _collect_architecture_components(ctx)

    arch_json = ctx.actions.declare_file(ctx.label.name + "/architecture.json")
    ctx.actions.write(
        output = arch_json,
        content = json.encode_indent({"components": architecture_components}, indent = "  "),
    )

    diagram_fbs = _collect_diagram_fbs(ctx, all_units)
    output_files.append(_run_diagram_links(ctx, arch_json, diagram_fbs))
    output_files.append(arch_json)

    # =========================================================================
    # Structural findings: pure Starlark, reported by the verdict test.
    # =========================================================================

    maturity_subjects = [
        struct(kind = "unit", label = unit.label, maturity = unit[UnitInfo].maturity)
        for unit in all_units.values()
    ]
    maturity_subjects.extend([
        struct(kind = "component", label = component.label, maturity = component[ComponentInfo].maturity)
        for component in _collect_components_recursive(ctx.attr.components)
    ])
    maturity_subjects.extend([
        struct(kind = "architectural design", label = ad.label, maturity = ad[ArchitecturalDesignInfo].maturity)
        for ad in ctx.attr.architectural_design
        if ArchitecturalDesignInfo in ad
    ])
    dependable_element_deps = [dep[DependableElementInfo] for dep in ctx.attr.processed_deps if DependableElementInfo in dep]
    maturity_subjects.extend([
        struct(kind = "dependable element", label = dep.label, maturity = dep.maturity)
        for dep in dependable_element_deps
    ])
    findings = structural_findings(
        label = ctx.label.same_package_label(ctx.attr.module_name),
        maturity = ctx.attr.maturity,
        integrity_level = ctx.attr.integrity_level,
        certified_scopes = depset(transitive = collected_certified_scopes).to_list(),
        unit_dependency_closures = depset(transitive = collected_dependent_labels).to_list(),
        integrity_dependencies = dependable_element_deps,
        maturity_subjects = maturity_subjects,
    )
    validation_inputs = _write_validation_inputs(ctx, arch_json, diagram_fbs)
    structural_findings_file = _write_structural_findings(ctx, findings)

    # =========================================================================
    # Lobster Traceability: Dependable Element Level
    # Builds the multi-level traceability report (Feature/Assumed-System
    # Requirements, Component Requirements, Unit Test, Test Case Coverage,
    # Architecture, Public API, Failure Modes, Root Causes, own Assumptions of
    # Use, Root Cause Assessments).
    # The report is produced whenever any level has data; each level and its
    # `trace to:` coverage edges are emitted only when relevant. In release
    # mode every checking level (Unit Test, Test Case Coverage, Architecture,
    # Failure Modes, Root Cause Assessments) is emitted even when empty, so a
    # missing unit test / coverage / architecture allocation / public API
    # characterization / root cause assessment fails the traceability check
    # (see the strict handling below).
    # =========================================================================

    # Collect feature requirement .lobster files from requirements targets
    req_sources = collect_requirement_sources(ctx.attr.requirements)
    feat_req_lobster_depset = depset(transitive = req_sources.feature)
    asr_lobster_depset = depset(transitive = req_sources.assumed_system)

    comp_req_lobster_files = []
    comp_test_results = []
    comp_integration_tests = []
    comp_integration_test_results = []
    comp_arch_lobster_files = []
    for comp_target in ctx.attr.components:
        if ComponentInfo in comp_target:
            comp_info = comp_target[ComponentInfo]
            if comp_info.requirements_transitive:
                comp_req_lobster_files.append(comp_info.requirements_transitive)
            comp_test_results.append(getattr(comp_info, "test_results", depset()))
            comp_integration_tests.append(comp_info.integration_tests)
            comp_integration_test_results.append(comp_info.integration_test_results)
            if comp_info.architecture:
                comp_arch_lobster_files.append(comp_info.architecture)

    comp_req_lobster_depset = depset(transitive = comp_req_lobster_files)

    # A test target may be attached to units of different components (siblings
    # or parent and child), each reporting it. It is converted once here so
    # lobster sees every test item a single time.
    comp_test_list = []
    if comp_test_results:
        comp_test_list = [build_gtest_lobster(unique_test_reports(comp_test_results))]
    comp_arch_lobster_depset = depset(transitive = comp_arch_lobster_files)
    check_unique_test_labels(
        ctx.label,
        depset(transitive = comp_test_results),
        depset(transitive = comp_integration_test_results),
    )
    comp_integration_test_list = depset(transitive = comp_integration_tests).to_list()

    # Test-case-coverage lock check: run test_runner once per component that has a
    # test_case_coverage_lock_file.  Maturity controls whether drift is an error or a
    # warning — matching the existing certified-scope / validation pattern.
    # ComponentTestCaseCoverageInfo is only present on components that declared test_case_coverage_lock.
    # ComponentInfo.requirements is CompReq-only (FeatReq/AssumedSystemReq are
    # kept in a separate depset by _component_impl and not included here).
    coverage_lobster_files = []
    for comp_target in ctx.attr.components:
        if ComponentTestCaseCoverageInfo not in comp_target:
            continue
        cov_info = comp_target[ComponentTestCaseCoverageInfo]
        if not cov_info.test_case_coverage_lock_file:
            continue

        comp_info = comp_target[ComponentInfo]
        req_files = comp_info.requirements.to_list()
        gtest_lobster = cov_info.gtest_lobster_file
        if not gtest_lobster:
            # ComponentTestCaseCoverageInfo always carries a gtest_lobster_file
            # from _component_impl; a missing one here means the provider
            # contract was violated (e.g. a hand-rolled provider elsewhere).
            # Fail with a clear message instead of passing None into
            # ctx.actions.run, which would produce an opaque analysis error.
            fail("ComponentTestCaseCoverageInfo.gtest_lobster_file is missing for {}".format(comp_target.label))
        lock_file = cov_info.test_case_coverage_lock_file

        # Label path keeps same-named components from different packages or
        # repos apart.
        comp_path = _label_path(comp_target.label)

        # Write req lobster manifest (exec paths — used inside the build action sandbox)
        cov_req_manifest = ctx.actions.declare_file(
            "{}/test_case_coverage/{}.manifest.txt".format(ctx.label.name, comp_path),
        )
        ctx.actions.write(
            output = cov_req_manifest,
            content = requirement_manifest(req_files, "path"),
        )

        # Manifest of the test_specification JSON files that test cases may
        # reference via RecordProperty("test-spec", ...), each with the label
        # as written in the unit's test_specs.
        test_specs = cov_info.test_specs.to_list()
        test_spec_files = [s.spec_json for s in test_specs]
        cov_spec_manifest = ctx.actions.declare_file(
            "{}/test_case_coverage/{}.spec_manifest.txt".format(ctx.label.name, comp_path),
        )
        ctx.actions.write(
            output = cov_spec_manifest,
            content = test_spec_manifest(test_specs, "path"),
        )

        cov_lobster = ctx.actions.declare_file(
            "{}/test_case_coverage/{}.lobster".format(ctx.label.name, comp_path),
        )

        cov_args = tool_flag(ctx.attr.maturity, "--allow-check-failures")

        integration_inputs = []
        if cov_info.integration_test_lobster_file:
            integration_inputs.append(cov_info.integration_test_lobster_file)

        ctx.actions.run(
            executable = ctx.executable._test_runner,
            inputs = depset(req_files + test_spec_files + integration_inputs + [gtest_lobster, cov_req_manifest, cov_spec_manifest, lock_file]),
            outputs = [cov_lobster],
            arguments = cov_args,
            env = coverage_env(
                "path",
                cov_req_manifest,
                gtest_lobster,
                cov_spec_manifest,
                comp_target.label,
                cov_info.integration_test_lobster_file,
            ) | {
                "TEST_CASE_COVERAGE_LOCK_FILE": lock_file.path,
                "TEST_CASE_COVERAGE_LOBSTER_OUTPUT": cov_lobster.path,
            },
            mnemonic = "ComponentTestCaseCoverageLockCheck",
            progress_message = "Checking test case coverage lock for {}".format(comp_target.label),
        )
        coverage_lobster_files.append(cov_lobster)

    # Collect safety analysis lobster files from dependability_analysis targets
    sa_lobster_files = {}  # canonical name -> list of Files, merged from all DA targets
    for da_target in ctx.attr.dependability_analysis:
        if DependabilityAnalysisInfo in da_target:
            da_info = da_target[DependabilityAnalysisInfo]
            merge_file_lists_by_name(sa_lobster_files, da_info.lobster_files)

    # An item shared by several dependability analyses is kept once.
    for name in list(sa_lobster_files.keys()):
        sa_lobster_files[name], merged_files = merge_lobster_files(
            ctx,
            sa_lobster_files[name],
            "{}/merged_{}".format(ctx.label.name, name),
        )
        output_files.extend(merged_files)

    # Collect public api lobster files from architectural_design targets
    public_api_lobster_list = []
    for ad_target in ctx.attr.architectural_design:
        if ArchitecturalDesignInfo in ad_target:
            public_api_lobster_list += ad_target[ArchitecturalDesignInfo].public_api_lobster_files.to_list()

    # Build the DE-level lobster report if feature and component traces exist
    feat_req_list = feat_req_lobster_depset.to_list()
    asr_list = asr_lobster_depset.to_list()

    comp_req_list = comp_req_lobster_depset.to_list()
    comp_arch_list = comp_arch_lobster_depset.to_list()
    interface_req_list = public_api_lobster_list
    fm_list = sa_lobster_files.get("failuremodes.lobster", [])
    rc_list = sa_lobster_files.get("fta_root_causes.lobster", [])
    assessment_list = sa_lobster_files.get("assessments.lobster", [])

    # =========================================================================
    # AoU Forwarding: collect own AoUs and received AoUs from deps
    # =========================================================================

    # Own AoUs are the measures of the safety analyses.
    own_aou_lobster_files = [
        aou_target[AssumptionsOfUseInfo].aou_lobster
        for aou_target in _own_aou_targets(ctx)
    ]
    own_aou_lobster_depset = depset(transitive = own_aou_lobster_files)
    own_aou_list = own_aou_lobster_depset.to_list()

    # Collect forwarded AoU lobster files from deps (received AoUs). The same
    # AoU can arrive along several paths; the merge keeps one item per tag,
    # preferring the files of the defining elements.
    received_own_lobster = []
    received_chain_lobster = []
    for dep in ctx.attr.processed_deps:
        if ForwardedAoUInfo in dep:
            fwd_info = dep[ForwardedAoUInfo]
            received_own_lobster.append(fwd_info.own_aou_lobster)
            received_chain_lobster.append(fwd_info.chain_forwarded_lobster)

    received_own_list = depset(transitive = received_own_lobster).to_list()
    received_aou_list = received_own_list + [
        f
        for f in depset(transitive = received_chain_lobster).to_list()
        if f not in received_own_list
    ]
    received_aou_list, merged_aous = merge_lobster_files(
        ctx,
        received_aou_list,
        "{}/received_aous.lobster".format(ctx.label.name),
    )
    output_files.extend(merged_aous)

    # Chain-forwarding: if aou_forwarding YAML is provided, filter received AoUs.
    # The tool also runs without received AoUs, so entries naming a missing
    # AoU fail the build.
    chain_forwarded_lobster_depset = depset()
    forwarded_aou_markers_list = []
    if ctx.file.aou_forwarding:
        chain_forwarded_lobster_file = ctx.actions.declare_file(
            ctx.label.name + "/chain_forwarded_aous.lobster",
        )
        forwarded_aou_markers_file = ctx.actions.declare_file(
            ctx.label.name + "/forwarded_aou_markers.lobster",
        )
        fwd_args = ctx.actions.args()
        fwd_args.add("--yaml", ctx.file.aou_forwarding)
        fwd_args.add("--output", chain_forwarded_lobster_file)
        fwd_args.add("--markers-output", forwarded_aou_markers_file)
        fwd_args.add("--input-lobster")
        fwd_args.add_all(received_aou_list)
        ctx.actions.run(
            inputs = [ctx.file.aou_forwarding] + received_aou_list,
            outputs = [chain_forwarded_lobster_file, forwarded_aou_markers_file],
            executable = ctx.executable._aou_forwarding_tool,
            arguments = [fwd_args],
            progress_message = "Filtering chain-forwarded AoUs for %s" % ctx.label.name,
            mnemonic = "AoUForwarding",
        )
        chain_forwarded_lobster_depset = depset([chain_forwarded_lobster_file])
        forwarded_aou_markers_list = [forwarded_aou_markers_file]
        output_files.append(chain_forwarded_lobster_file)
        output_files.append(forwarded_aou_markers_file)

    manual_analysis_by_path = {}
    for target in ctx.attr.manual_analysis:
        files_by_path = {
            file.path: file
            for file in target[DefaultInfo].files.to_list()
        }
        for path in target[LobsterProvider].lobster_input.values():
            if path not in files_by_path:
                fail("manual_analysis target {} must export LOBSTER input '{}' in DefaultInfo.files".format(target.label, path))
            manual_analysis_by_path[path] = files_by_path[path]
    manual_analysis_files = manual_analysis_by_path.values()

    traceability_sources = struct(
        asr = asr_list,
        feature_requirements = feat_req_list,
        received_aous = received_aou_list,
        component_requirements = comp_req_list,
        unit_tests = comp_test_list,
        integration_tests = comp_integration_test_list,
        coverage = coverage_lobster_files,
        architecture = comp_arch_list,
        public_api = interface_req_list,
        failure_modes = fm_list,
        root_causes = rc_list,
        assessments = assessment_list,
        own_aous = own_aou_list,
        forwarded_aou_markers = forwarded_aou_markers_list,
        manual_analysis = manual_analysis_files,
    )
    traceability_report = build_de_traceability_report(ctx, sources = traceability_sources)
    verdict_traceability_report = build_de_traceability_report(
        ctx,
        sources = traceability_sources,
        report_name = "de_verdict_traceability",
        scoped = True,
        include_rst = False,
    )
    verdict_inputs = _DependableElementVerdictInputsInfo(
        validation_inputs = validation_inputs,
        validation_files = [arch_json] + diagram_fbs.static + diagram_fbs.dynamic,
        structural_findings = structural_findings_file,
        trlc_files = _collect_all_trlc_files(ctx),
        traceability_report = verdict_traceability_report.report,
        coverage_checks = coverage_lobster_files,
    )
    lobster_report_file = traceability_report.report
    lobster_html_report = traceability_report.html_report
    lobster_rst_dir = traceability_report.rst_dir
    output_files.extend(traceability_report.output_files)

    # Now that lobster_rst_dir's final value is known, finish the Traceability
    # section page and render index.rst. This must come after the lobster
    # block above so the toctree entry is added if and only if
    # traceability_report/index.rst actually gets generated.
    traceability_entries = (
        ["{}/index".format(TRACEABILITY_RST_DIR)] if lobster_rst_dir != None else []
    )
    traceability_ref = _section_page(
        "traceability",
        "Traceability",
        traceability_entries,
    )

    section_refs = [
        ref
        for ref in [
            assumed_system_ref,
            software_arch_ref,
            components_ref,
            traceability_ref,
            checklists_ref,
            glossary_ref,
        ]
        if ref != None
    ]

    # Render the index.rst using the template
    title = ctx.attr.module_name
    underline = "=" * len(title)

    ctx.actions.expand_template(
        template = ctx.file.template,
        output = index_rst,
        substitutions = {
            "{title}": title,
            "{underline}": underline,
            "{sections}": "\n   ".join(section_refs),
            "{submodules}": deps_links,
            "{tooling_version}": TOOLING_VERSION,
        },
    )

    return [
        DefaultInfo(files = depset(output_files)),
        SphinxIndexFileInfo(index_file = index_rst),
        CertifiedScope(transitive_scopes = depset(transitive = collected_certified_scopes)),
        DependableElementInfo(
            integrity_level = ctx.attr.integrity_level,
            label = ctx.label.same_package_label(ctx.attr.module_name),
            maturity = ctx.attr.maturity,
        ),
        DependableElementLobsterInfo(
            lobster_report = lobster_report_file,
            lobster_html_report = lobster_html_report,
            lobster_rst_dir = lobster_rst_dir,
        ),
        ForwardedAoUInfo(
            own_aou_lobster = own_aou_lobster_depset,
            chain_forwarded_lobster = chain_forwarded_lobster_depset,
        ),
        verdict_inputs,
        OutputGroupInfo(
            score_index = depset(output_files),
            # Deprecated: always empty, removed in 4.0.0.
            debug = depset(),
        ),
    ]

def _dependable_element_index_attrs():
    attrs = {
        "module_name": attr.string(
            mandatory = True,
            doc = "Name of the dependable element module (used as document title)",
        ),
        "requirements": attr.label_list(
            mandatory = True,
            providers = [[FeatureRequirementsInfo], [AssumedSystemRequirementsInfo]],
            doc = "Feature or assumed system requirements targets.",
        ),
        "architectural_design": attr.label_list(
            mandatory = True,
            doc = "Architectural design targets or files.",
        ),
        "dependability_analysis": attr.label_list(
            mandatory = True,
            doc = "Dependability analysis targets or files.",
        ),
        "components": attr.label_list(
            mandatory = True,
            providers = [[ComponentInfo], [UnitInfo]],
            aspects = [collect_current_architecture_aspect],
            doc = "Component targets (aspect is applied here and passed to subrule). " +
                  "Unit targets are rejected; wrap them in a component.",
        ),
        "tests": attr.label_list(
            default = [],
            doc = "Integration tests for the dependable element. Neither executed nor traced; " +
                  "attach googletest targets to component() `tests` to trace them.",
        ),
        "checklists": attr.label_list(
            default = [],
            doc = "Safety checklists targets or files.",
        ),
        "manual_analysis": attr.label_list(
            default = [],
            providers = [LobsterProvider],
            doc = "Manual analysis evidence declared by LobsterProvider and exported in DefaultInfo.files.",
        ),
        "glossary": attr.label_list(
            default = [],
            doc = "Glossary targets or files defining terminology and definitions.",
        ),
        "template": attr.label(
            allow_single_file = [".rst"],
            mandatory = True,
            doc = "Template file for generating index.rst",
        ),
        "section_template": attr.label(
            allow_single_file = [".rst"],
            mandatory = True,
            doc = "Template file for generating section pages (Assumed System, Software Arch, ...).",
        ),
        "deps": attr.label_list(
            default = [],
            doc = "Dependencies on other dependable element modules (submodules).",
        ),
        "processed_deps": attr.label_list(
            default = [],
            doc = "Direct dependable-element targets used for provider collection.",
        ),
        "aou_forwarding": attr.label(
            allow_single_file = [".yaml", ".yml"],
            default = None,
            doc = "Optional YAML file listing received AoU IDs to further-forward to this element's own dependees. Only needed for chain-forwarding.",
        ),
        "integrity_level": attr.string(
            mandatory = True,
            values = INTEGRITY_LEVELS,
            doc = "Integrity level of the dependable element. Allowed values: 'QM', 'A', 'B', 'C', 'D' (D > C > B > A > QM).",
        ),
        "maturity": maturity_attr(
            doc = "Maturity level of the dependable element. 'release' (default) fails the verdict test on safety findings; 'development' warns and continues.",
        ),
        "generate_html_report": attr.bool(
            default = False,
            doc = "Whether to additionally generate a standalone LOBSTER HTML traceability report. Off by default: it is not consumed anywhere (Sphinx renders the multi-page RST report instead) and only adds a build action.",
        ),
        "_lobster_de_template": attr.label(
            default = Label("//bazel/rules/rules_score/lobster/config:lobster_de_template"),
            allow_single_file = True,
            doc = "Lobster config template for dependable element traceability.",
        ),
        "_lobster_report_tool": attr.label(
            default = Label("@lobster//:lobster-report"),
            executable = True,
            cfg = "exec",
            doc = "LOBSTER report tool for the scoped dependable-element verdict report.",
        ),
        "_lobster_rst_report": attr.label(
            default = Label("//tools/lobster_rst_report:lobster-rst-report"),
            executable = True,
            cfg = "exec",
            doc = "Lobster RST report tool for generating the multi-page Sphinx traceability report.",
        ),
        "_graphviz": attr.label(
            default = Label("//third_party/docs_runtime:dot"),
            executable = True,
            cfg = "exec",
            doc = "Hermetic Graphviz dot passed as GRAPHVIZ_DOT to lobster_rst_report so the tracing-policy diagram is rendered without a host-installed dot.",
        ),
        "_aou_forwarding_tool": attr.label(
            default = Label("//bazel/rules/rules_score:aou_forwarding_to_lobster"),
            executable = True,
            cfg = "exec",
            doc = "Tool for filtering received AoU lobster entries based on chain-forwarding YAML.",
        ),
        "_test_runner": attr.label(
            default = Label("//bazel/rules/rules_score/src/test_case_coverage:test_runner"),
            executable = True,
            cfg = "exec",
            doc = "test_case_coverage test runner — checks test_case_coverage.lock.yaml for each component; maturity controls error vs. warning.",
        ),
    }
    attrs.update(VALIDATION_ATTRS)
    attrs.update(VERBOSITY_ATTR)
    attrs.update(MERGE_LOBSTER_ITEMS_ATTR)
    return attrs

_dependable_element_index = rule(
    implementation = _dependable_element_index_impl,
    doc = """Generates index.rst file with references to dependable element artifacts.

    Despite the name, this is not merely an internal implementation detail:
    it composes the documentation and evidence outputs. Cross-element providers
    are consumed from the public `<dep>` target.
    """,
    attrs = _dependable_element_index_attrs(),
    subrules = LOBSTER_REPORT_SUBRULES,
)

# ============================================================================
# Main Dependable Element Rule (test)
# ============================================================================

def _validation_step(ctx, verdict_inputs):
    return validation_step(
        ctx,
        profile = PROFILES.DEPENDABLE_ELEMENT,
        validation_inputs = verdict_inputs.validation_inputs,
        maturity = ctx.attr.maturity,
        log_level = get_log_level(ctx),
    )

def _trlc_checks_step(ctx, trlc_files):
    return struct(
        tool = ctx.attr._trlc_check_runner,
        args = ["--no-lint", "--brief"] +
               [arg for check in ctx.attr._trlc_checks for arg in ("--check", check)] +
               tool_flag(ctx.attr.maturity, "--warn-only") +
               [f.short_path for f in trlc_files],
    )

def _dependable_element_impl(ctx):
    """Build the public facade and test-phase dependable-element verdict."""
    sphinx_dep = ctx.attr.sphinx_module_dep
    index_dep = ctx.attr.index_dep
    rst_dep = ctx.attr.rst_dep
    verdict_inputs = index_dep[_DependableElementVerdictInputsInfo]

    steps = [
        _validation_step(ctx, verdict_inputs),
        struct(findings = verdict_inputs.structural_findings, warn_only = is_development(ctx.attr.maturity)),
    ]
    inputs = [verdict_inputs.validation_inputs] + verdict_inputs.validation_files
    inputs.extend(verdict_inputs.coverage_checks)
    trlc_files = verdict_inputs.trlc_files.to_list()
    if trlc_files:
        steps.append(_trlc_checks_step(ctx, trlc_files))
        inputs.extend(trlc_files)
    if verdict_inputs.traceability_report:
        steps.append(lobster_ci_step(ctx, verdict_inputs.traceability_report, ctx.attr.maturity))
        inputs.append(verdict_inputs.traceability_report)
    verdict = verdict_test(ctx, steps = steps, inputs = inputs)

    return [
        DefaultInfo(
            executable = verdict.executable,
            files = depset([verdict.executable]),
            runfiles = verdict.runfiles,
        ),
        sphinx_dep[SphinxModuleInfo],
        index_dep[CertifiedScope],
        index_dep[DependableElementInfo],
        index_dep[DependableElementLobsterInfo],
        index_dep[ForwardedAoUInfo],
        index_dep[SphinxIndexFileInfo],
        rst_dep[SphinxDocsLibraryInfo],
        OutputGroupInfo(
            rules_score_docs = sphinx_dep[DefaultInfo].files,
            rules_score_rst = rst_dep[DefaultInfo].files,
            score_index = index_dep[OutputGroupInfo].score_index,
        ),
    ] + ([sphinx_dep[SphinxNeedsInfo]] if SphinxNeedsInfo in sphinx_dep else [])

_dependable_element_test = rule(
    implementation = _dependable_element_impl,
    doc = """Main dependable element target.

    Wraps the sphinx_module and exposes the dependable-element verdict test:
    ``bazel test <name>`` runs the dependable-element validation, the TRLC
    plugin checks, the structural findings (certified scope, integrity level,
    maturity) and scoped traceability checks.
    """,
    attrs = dict(LOBSTER_CI_ATTR | VALIDATION_TEST_ATTRS | VERBOSITY_ATTR, **{
        "index_dep": attr.label(
            mandatory = True,
            doc = "The <name>_index target generated by _dependable_element_index.",
        ),
        "sphinx_module_dep": attr.label(
            mandatory = True,
            doc = "The <name>_doc sphinx_module target providing SphinxModuleInfo.",
        ),
        "rst_dep": attr.label(
            mandatory = True,
            providers = [SphinxDocsLibraryInfo],
            doc = "The <name>_rst Sphinx documentation library.",
        ),
        "maturity": maturity_attr(
            doc = "Maturity level of the dependable element. 'release' (default) fails ``bazel test`` on findings; 'development' reports them as warnings.",
        ),
        "_trlc_check_runner": attr.label(
            default = Label("//bazel/rules/rules_score:trlc_check_runner"),
            executable = True,
            cfg = config.exec(exec_group = "test"),
            doc = "trlc CLI with plugin checks over the requirements of all levels; maturity controls error vs. warning.",
        ),
        "_trlc_checks": attr.string_list(
            default = [
                "trlc_checks.asil_coverage_check",
                "trlc_checks.version_pin_check",
            ],
            doc = "Plugin modules (check(symbols, mh)) the trlc_check_runner runs, each passed as --check.",
        ),
    }),
    test = True,
)

# ============================================================================
# Public Macro
# ============================================================================
# lobster-trace: Tools.ArchitectureModelingDependableElement
def _label_with_target_suffix(target, suffix):
    label = native.package_relative_label(target)
    return str(label.same_package_label(label.name + suffix))

def dependable_element(
        name,
        requirements,
        architectural_design,
        dependability_analysis,
        components,
        tests,
        integrity_level,
        checklists = [],
        glossary = [],
        deps = [],
        aou_forwarding = None,
        maturity = "release",
        generate_html_report = False,
        testonly = True,
        docs_prefix = "docs/sphinx/",
        manual_analysis = [],
        allow_persistent_workers = False,
        **kwargs):
    """Define a dependable element (Safety Element out of Context - SEooC) following S-CORE process guidelines.

    This macro creates a complete dependable element with integrated documentation
    generation. It generates an index.rst file referencing all artifacts and builds
    HTML documentation using the sphinx_module infrastructure.

    A dependable element is a safety-critical component that can be developed
    independently and integrated into different systems. It includes comprehensive
    documentation covering all aspects required for safety certification.

    Generated targets:

    - `<name>_index`: generated sources and evidence outputs.
    - `<name>`: lean test facade; its output groups select the outputs for consuming rules.
    - `<name>_doc`: HTML documentation.
    - `<name>_rst`: sources for an external Sphinx build.
    - `<name>.serve`: local documentation preview.
    - `<name>_doc_needs`: Sphinx-Needs JSON for cross-referencing.

    The facade exposes ``rules_score_docs``, ``rules_score_rst`` and
    ``score_index`` output groups. Its default outputs contain only the verdict
    executable; ``bazel test <name>`` does not build Sphinx documentation.

    Args:
        name: {type}`str` The name of the dependable element. Used as the base name for
            all generated targets.
        requirements: {type}`list[label]` Feature or assumed-system requirements targets.
        architectural_design: {type}`list[label]` List of labels to architectural_design targets that
            describe the software architecture and design decisions.
        dependability_analysis: {type}`list[label]` List of labels to dependability_analysis targets
            containing safety analysis results (FMEA, FMEDA, FTA, DFA, etc.).
            The AoUs the element exposes to its dependees are the `safety_measures`
            of their safety_analysis targets.
        components: {type}`list[label]` Component targets that implement this element. Wrap units
            in a component; units cannot be attached directly.
        tests: {type}`list[label]` System-level test labels. These are neither executed nor traced;
            attach GoogleTest targets to components for traced integration tests.
        integrity_level: {type}`str` Integrity level of the dependable element. Allowed values:
            'QM', 'A', 'B', 'C', 'D' (D > C > B > A > QM). A dependable element must not
            depend on elements with a lower integrity level than its own.
        checklists: {type}`list[label]` Optional list of labels to .rst or .md files containing
            safety checklists and verification documents.
        manual_analysis: {type}`list[label]` Optional manual analysis targets whose LOBSTER evidence
            traces directly to received AoUs in the aggregated report.
            Every LobsterProvider input must also be exported in DefaultInfo.files;
            evidence available only through runfiles is not supported.
        glossary: {type}`list[label]` Optional glossary targets providing terminology and definitions.
        deps: {type}`list[label]` Optional list of other dependable element targets this element depends on.
            Cross-references will work automatically.
        aou_forwarding: {type}`label | None` Optional label to a YAML file listing received AoU IDs
            to further-forward to this element's own dependees. Only needed for
            chain-forwarding received AoUs that this element cannot handle.
        maturity: {type}`str` 'release' (default) fails the test on certified-scope,
            integrity-level, maturity, architecture-consistency, ASIL-coverage, or
            traceability violations. 'development' downgrades these findings to
            warnings; malformed inputs still fail.
        generate_html_report: {type}`bool` If True, additionally generate a standalone
            LOBSTER HTML traceability report. Off by default: it is not
            consumed anywhere (Sphinx renders the multi-page RST report
            instead) and only adds a build action.
        testonly: {type}`bool` If True, only testonly targets can depend on this target.
        docs_prefix: {type}`str` Prefix under which the generated `<name>_rst` sphinx_docs_library
            exposes its RST sources, so that an external Sphinx build can embed it via
            `docs_library_deps`. Defaults to "docs/sphinx/" (the doc root convention used
            by the communication repo); override when consuming from a different
            directory layout (e.g. "documentation/sphinx/"). `sphinx_module`'s
            own srcs are staged with the consuming package's name stripped, so
            this prefix must be relative to that stripped source root, not the
            full Bazel package path — do not prepend the package path (e.g. NOT
            "bazel/rules/rules_score/docs/sphinx/"), or the generated RST will
            land outside the embedding build's source directory and be
            unreachable.
        allow_persistent_workers: {type}`bool` (experimental) If True, the `<name>_doc` HTML Sphinx
            build may run as a Bazel persistent worker. Off by default: removed source
            pages can survive as stale output across worker-reused builds. See
            `sphinx_module.allow_persistent_workers`.
        **kwargs: {type}`dict` Common Bazel attributes, including `visibility` and `tags`.
    """
    kwargs["tags"] = rules_score_tags(kwargs.get("tags"))

    # Step 1: Generate index.rst and collect all artifacts
    _dependable_element_index(
        name = name + "_index",
        module_name = name,
        template = Label("//bazel/rules/rules_score:templates/dependable_element_index.template.rst"),
        section_template = Label("//bazel/rules/rules_score:templates/section_page.template.rst"),
        requirements = requirements,
        components = components,
        architectural_design = architectural_design,
        dependability_analysis = dependability_analysis,
        checklists = checklists,
        manual_analysis = manual_analysis,
        glossary = glossary,
        tests = tests,
        deps = deps,
        processed_deps = deps,
        aou_forwarding = aou_forwarding,
        integrity_level = integrity_level,
        maturity = maturity,
        generate_html_report = generate_html_report,
        testonly = testonly,
        **kwargs
    )

    # Step 2: Create sphinx_module using generated index and artifacts.
    # Internal deps use the <dep>_doc variant so that sphinx_module can resolve
    # <dep>_doc (SphinxModuleInfo) and <dep>_doc_needs (SphinxNeedsInfo).
    sphinx_module(
        name = name + "_doc",
        srcs = [":" + name + "_index"],
        index = ":" + name + "_index",
        deps = [_label_with_target_suffix(d, _DOC_TARGET_SUFFIX) for d in deps],
        allow_persistent_workers = allow_persistent_workers,
        testonly = testonly,
        **kwargs
    )

    # Step 3: Create the main <name> target:
    # - is a test rule (bazel test <name> runs the verdict: architecture validation, TRLC checks, lobster)
    # - forwards SphinxModuleInfo / SphinxNeedsInfo so callers can use it as a
    #   sphinx dependency without knowing about the internal _doc split
    _dependable_element_test(
        name = name,
        index_dep = ":" + name + "_index",
        sphinx_module_dep = ":" + name + "_doc",
        rst_dep = ":" + name + "_rst",
        maturity = maturity,
        testonly = testonly,
        **kwargs
    )

    # Step 4: Expose generated RST sources as a sphinx_docs_library so that
    # external Sphinx builds can include this dependable element's content
    # directly in their navigation tree (via docs_library_deps).
    sphinx_docs_library(
        name = name + "_rst",
        srcs = [":" + name + "_index"],
        prefix = docs_prefix,
        tags = kwargs.get("tags"),
        testonly = testonly,
        visibility = ["//visibility:public"],
    )

    # Step 5: Alias the internal "<name>_doc.serve" preview binary to
    # "<name>.serve" so callers can preview docs without knowing about the
    # internal _doc split (mirrors the sphinx_module_dep facade in Step 3).
    native.alias(
        name = name + ".serve",
        actual = ":" + name + "_doc.serve",
        tags = rules_score_tags(["manual"]),
        testonly = testonly,
        visibility = kwargs.get("visibility"),
    )
