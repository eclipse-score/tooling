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

load("@bazel_skylib//lib:paths.bzl", "paths")
load(
    "@lobster//:lobster.bzl",
    "LobsterProvider",
    "subrule_lobster_gtest",
    "subrule_lobster_html_report",
    "subrule_lobster_report",
)
load("@lobster_capabilities//:capabilities.bzl", "SUPPORTS_DERIVE_GWT_FROM_TEST_NAME")
load("@rules_python//sphinxdocs:sphinx_docs_library.bzl", "sphinx_docs_library")
load("@tooling_provenance//:provenance.bzl", "TOOLING_VERSION")
load("@trlc//:trlc.bzl", "TrlcProviderInfo")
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
load(
    "//bazel/rules/rules_score/private:certified_scope.bzl",
    "build_scope_index",
    "collect_scope_violations",
)
load("//bazel/rules/rules_score/private:label_path.bzl", _label_path = "label_path", _repo_segment = "repo_segment")
load(
    "//bazel/rules/rules_score/private:lobster_config.bzl",
    "MERGE_LOBSTER_ITEMS_ATTR",
    "check_unique_test_labels",
    "format_lobster_block",
    "merge_lobster_files",
    "unique_test_reports",
)
load("//bazel/rules/rules_score/private:sphinx_module.bzl", "sphinx_module")
load("//bazel/rules/rules_score/private:validation.bzl", "PROFILES", "VALIDATION_ATTRS", "run_validation")
load("//bazel/rules/rules_score/private:verbosity.bzl", "VERBOSITY_ATTR", "get_log_level")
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
# Integrity Level Definitions
# ============================================================================

# Allowed integrity levels in ascending order of stringency (A = lowest, D = highest).
_INTEGRITY_LEVELS = ["QM", "A", "B", "C", "D"]

# Maps each integrity level to a numeric rank for comparison.
_INTEGRITY_LEVEL_RANK = {level: rank for rank, level in enumerate(_INTEGRITY_LEVELS)}

# ============================================================================
# Helper Functions for Documentation Generation
# ============================================================================

def _make_toctree(caption, entries, maxdepth = 1):
    """Return a toctree RST block with a caption, or empty string if entries is empty."""
    if not entries:
        return ""
    return ".. toctree::\n   :maxdepth: {maxdepth}\n   :caption: {caption}\n\n   {entries}".format(
        maxdepth = maxdepth,
        caption = caption,
        entries = "\n   ".join(entries),
    )

def _label_string(label):
    repo = "@" + _repo_segment(label) if label.repo_name else ""
    return "{}//{}:{}".format(repo, label.package, label.name)

def _label_title(label):
    """Return `label` as an RST inline literal, so a trailing `_` or `*` stays plain text."""
    return "``" + _label_string(label) + "``"

def _get_sphinx_files(target):
    return target[SphinxSourcesInfo].deps.to_list()

def _filter_doc_files(files):
    """Filter files to only include documentation files.

    Args:
        files: List of files to filter

    Returns:
        List of documentation files
    """
    return [
        f
        for f in files
        if f.extension in [
            "rst",
            "md",
            "puml",
            "iuml",
            "plantuml",
            "png",
            "svg",
            "inc",
            "json",
            "jpg",
            "jpeg",
            "gif",
            "pdf",
            "csv",
            "txt",
            "yaml",
            "yml",
        ]
    ]

def _find_common_directory(files):
    """Find the longest common directory path for a list of files.

    Args:
        files: List of File objects

    Returns:
        String representing the common directory path, or empty string if none
    """
    if not files:
        return ""

    # Use short_path (workspace-relative), not dirname/.path (execroot-relative):
    # a source file's .path is under the source tree while a generated file's
    # .path is under bazel-out/<cfg>/bin/..., so mixing source and generated
    # files in the same call would make their dirnames share no common prefix
    # at all and collapse `common` to "" here, and in _compute_relative_path
    # make every file fail the startswith check and fall back to its bare
    # basename — silently flattening the staged tree and risking
    # declare_file() collisions between same-named files from different dirs.
    # short_path is normalized to the same source-relative shape regardless
    # of whether the file is a source or a generated artifact.
    dirs = [paths.dirname(f.short_path) for f in files]

    if not dirs:
        return ""

    # Start with first directory
    common = dirs[0]

    # Iterate through all directories to find common prefix
    for d in dirs[1:]:
        # Find common prefix between common and d
        # Split into path components
        common_parts = common.split("/")
        d_parts = d.split("/")

        # Find matching prefix
        new_common_parts = []
        for i in range(min(len(common_parts), len(d_parts))):
            if common_parts[i] == d_parts[i]:
                new_common_parts.append(common_parts[i])
            else:
                break

        common = "/".join(new_common_parts)

        if not common:
            break

    return common

def _compute_relative_path(file, common_dir):
    """Compute relative path from common directory to file.

    Args:
        file: File object
        common_dir: Common directory path string

    Returns:
        String containing the relative path
    """

    # Must match the short_path basis _find_common_directory() computed
    # common_dir from — see the comment there for why .dirname (execroot
    # path) would silently mismatch generated files.
    file_dir = paths.dirname(file.short_path)

    if not common_dir:
        return file.basename

    if file_dir == common_dir:
        return file.basename

    # Match on path segments, not raw string prefix: "docs2".startswith("docs")
    # is true but "docs2" is not nested under "docs".
    if not file_dir.startswith(common_dir + "/"):
        return file.basename

    relative_subdir = file_dir[len(common_dir):].lstrip("/")
    return relative_subdir + "/" + file.basename

def _is_document_file(file):
    """Check if file should be included in toctree.

    Args:
        file: File object

    Returns:
        Boolean indicating if file is a document (.rst or .md)
    """
    return file.extension in ["rst", "md"]

def _check_staged_path(seen_paths, declared_relative_path, source_label, errors):
    """Record one path this dependable_element is about to stage, appending a
    readable message (naming both source labels) to `errors` if a different
    label already claimed the same path.

    Bazel's own `declare_file()` collision ("conflicting actions") error
    names only actions/outputs, not the two source labels a documentation
    author would actually need to fix -- so callers `fail()` on `errors`
    themselves once all staging for this rule has been planned. That only
    works if callers also skip staging (declare_file/symlink) a path this
    function reports as colliding: registering the same output twice trips
    Bazel's own action-conflict detection immediately, before this rule's
    `fail()` is ever reached.

    Args:
        seen_paths: Dict from declared relative path (e.g.
            "architectural_design/_main/pkg/foo/index.rst") to the label (as a string)
            that already staged it this rule instantiation; mutated in place.
        declared_relative_path: The path this file is about to be staged at,
            relative to `ctx.label.name`.
        source_label: The `Label` (or file path string) this file came from.
        errors: List of human-readable collision messages; mutated in place.

    Returns:
        True if `declared_relative_path` collides with a path already seen
        (an error was appended; the caller must not stage this file), False
        if it was newly recorded and is safe to stage.
    """
    existing = seen_paths.get(declared_relative_path)
    if existing != None:
        if existing == str(source_label):
            # Reachable within one label: _compute_relative_path falls back to
            # the bare basename for files outside the label's common_dir.
            errors.append(
                "'{}' would be staged twice from {}; two of its files resolve to the same relative path -- rename one".format(
                    declared_relative_path,
                    source_label,
                ),
            )
        else:
            errors.append(
                "'{}' would be staged by both {} and {}; rename one of the conflicting files".format(
                    declared_relative_path,
                    existing,
                    source_label,
                ),
            )
        return True
    seen_paths[declared_relative_path] = str(source_label)
    return False

def _create_artifact_symlink(ctx, artifact_name, artifact_file, relative_path):
    """Create symlink for artifact file in output directory.

    Args:
        ctx: Rule context
        artifact_name: Name of artifact type (e.g., "architectural_design")
        artifact_file: Source file
        relative_path: Relative path within artifact directory

    Returns:
        Declared output file
    """
    output_file = ctx.actions.declare_file(
        ctx.label.name + "/" + artifact_name + "/" + relative_path,
    )

    ctx.actions.symlink(
        output = output_file,
        target_file = artifact_file,
    )

    return output_file

def _process_artifact_files(ctx, artifact_name, label, seen_paths, errors, path_prefix = ""):
    """Process all files from a single label for a given artifact type.

    Args:
        ctx: Rule context
        artifact_name: Name of artifact type
        label: Label to process
        seen_paths: Dict accumulating declared_relative_path -> source label
            across every artifact section this dependable_element stages, so
            cross-label collisions are caught with a readable message (see
            _check_staged_path); mutated in place.
        errors: List collecting collision messages from `seen_paths`;
            mutated in place.
        path_prefix: Optional prefix inserted before each file's relative
            path, to disambiguate output paths when 2+ labels attach to the
            same artifact_name attribute.

    Returns:
        Tuple of (output_files, index_references)
    """
    output_files = []
    index_refs = []

    # deps contains all files to symlink (own srcs + transitive children);
    # srcs are the toctree entries for this rule only.
    all_files = _get_sphinx_files(label)
    doc_files = _filter_doc_files(all_files)

    # aux_srcs are files to symlink but NOT add to the outer toctree index.
    aux_files = []
    if label[SphinxSourcesInfo].aux_srcs:
        aux_files = label[SphinxSourcesInfo].aux_srcs.to_list()

    if not doc_files and not aux_files:
        return (output_files, index_refs)

    # Build a lookup of srcs paths so we know which files are toctree entries.
    srcs_paths = {f.path: True for f in label[SphinxSourcesInfo].srcs.to_list()}

    # Find common directory across all files (regular + aux) to preserve hierarchy.
    common_dir = _find_common_directory(doc_files + aux_files)

    # Process regular deps files
    for artifact_file in doc_files:
        # Document files (rst/md) that are transitive deps but not owned by
        # this rule are already placed in their own artifact section.
        if _is_document_file(artifact_file) and artifact_file.path not in srcs_paths:
            continue

        relative_path = path_prefix + _compute_relative_path(artifact_file, common_dir)
        if _check_staged_path(seen_paths, artifact_name + "/" + relative_path, label.label, errors):
            # Staging a path already reported as colliding would trip Bazel's
            # own action-conflict detection before this rule's fail().
            continue

        # Create symlink
        output_file = _create_artifact_symlink(
            ctx,
            artifact_name,
            artifact_file,
            relative_path,
        )
        output_files.append(output_file)

        # Add to toctree index only for files directly owned by this rule.
        if _is_document_file(artifact_file):
            doc_path = artifact_name + "/" + relative_path
            doc_ref = doc_path.removesuffix(".rst").removesuffix(".md")
            index_refs.append(doc_ref)

    # Process aux_srcs: symlink without adding to outer toctree index.
    for artifact_file in aux_files:
        relative_path = path_prefix + _compute_relative_path(artifact_file, common_dir)
        if _check_staged_path(seen_paths, artifact_name + "/" + relative_path, label.label, errors):
            continue
        output_file = _create_artifact_symlink(
            ctx,
            artifact_name,
            artifact_file,
            relative_path,
        )
        output_files.append(output_file)

    return (output_files, index_refs)

def _architectural_design_root(files, target_name):
    """Return the staging root for one architectural_design label's files.

    Every file an architectural_design puts into SphinxSourcesInfo is declared
    under "<package>/<target name>/", so the staged layout is always
    "<target name>/<view>/...". `_find_common_directory` alone can't guarantee
    that: no file sits directly in "<target name>/", so the common directory
    may sink one level deeper. Truncating at the target-name segment pins it.

    Args:
        files: List of File objects from one architectural_design label.
        target_name: That label's target name.

    Returns:
        String staging root, or `_find_common_directory`'s result unchanged
        when no path segment matches `target_name`.
    """
    common_dir = _find_common_directory(files)
    parts = common_dir.split("/")
    for index in range(len(parts) - 1, -1, -1):
        if parts[index] == target_name:
            return "/".join(parts[:index + 1])
    return common_dir

def _process_architectural_design_files(ctx, label, seen_paths, errors, path_prefix = ""):
    """Process all files from an architectural_design label, returning output_files and classified refs.

    Args:
        ctx: Rule context
        label: The architectural_design label to process.
        seen_paths: Dict accumulating declared_relative_path -> source label
            across every artifact section this dependable_element stages
            (see _process_artifact_files); mutated in place.
        errors: List collecting collision messages; mutated in place.
        path_prefix: Prefix (the label path, e.g. "_main/pkg/my_arch_design/")
            inserted before each file's relative path. Applied whether or not
            a second architectural_design label is attached, so the staged
            layout -- and therefore the generated HTML URLs -- keeps the same
            shape as the dependable_element grows.

    Returns:
        Tuple of (output_files, refs_by_view, unclassified_refs), where
        refs_by_view is a dict keyed by each ARCH_VIEWS view name ("static",
        "dynamic", "public_api", "internal_api") mapping to that view's refs.
    """
    output_files = []
    refs_by_view = {view_name: [] for view_name, _ in ARCH_VIEWS}
    unclassified_refs = []

    all_files = _get_sphinx_files(label)
    doc_files = _filter_doc_files(all_files)

    aux_files = []
    if label[SphinxSourcesInfo].aux_srcs:
        aux_files = label[SphinxSourcesInfo].aux_srcs.to_list()

    if not doc_files and not aux_files:
        return (output_files, refs_by_view, unclassified_refs)

    srcs_paths = {f.path: True for f in label[SphinxSourcesInfo].srcs.to_list()}
    common_dir = _architectural_design_root(doc_files + aux_files, label.label.name)

    # Each view's top-level root index (the only file of that view present
    # in srcs_paths) is the single toctree entry surfaced for that view; map
    # its path back to the view name to classify it below.
    view_by_path = {}
    if ArchitecturalDesignInfo in label:
        info = label[ArchitecturalDesignInfo]
        for view_name, root_index in info.view_root_indexes.items():
            if root_index:
                view_by_path[root_index.path] = view_name

    for artifact_file in doc_files:
        if _is_document_file(artifact_file) and artifact_file.path not in srcs_paths:
            continue

        relative_path = path_prefix + _compute_relative_path(artifact_file, common_dir)
        if _check_staged_path(seen_paths, "architectural_design/" + relative_path, label.label, errors):
            # Staging a path already reported as colliding would trip Bazel's
            # own action-conflict detection before this rule's fail().
            continue

        output_file = _create_artifact_symlink(
            ctx,
            "architectural_design",
            artifact_file,
            relative_path,
        )
        output_files.append(output_file)

        if _is_document_file(artifact_file):
            doc_path = "architectural_design/" + relative_path
            doc_ref = doc_path.removesuffix(".rst").removesuffix(".md")
            view_name = view_by_path.get(artifact_file.path)
            if view_name in refs_by_view:
                refs_by_view[view_name].append(doc_ref)
            else:
                unclassified_refs.append(doc_ref)

    for artifact_file in aux_files:
        relative_path = path_prefix + _compute_relative_path(artifact_file, common_dir)
        if _check_staged_path(seen_paths, "architectural_design/" + relative_path, label.label, errors):
            continue
        output_file = _create_artifact_symlink(
            ctx,
            "architectural_design",
            artifact_file,
            relative_path,
        )
        output_files.append(output_file)

    return (output_files, refs_by_view, unclassified_refs)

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

def _process_artifact_type(ctx, artifact_name, seen_paths, errors):
    """Process all labels for a given artifact type.

    Args:
        ctx: Rule context
        artifact_name: Name of artifact type (e.g., "architectural_design")
        seen_paths: Dict accumulating declared_relative_path -> source label
            across every artifact section (see _process_artifact_files);
            passed through unchanged.
        errors: List collecting collision messages; mutated in place.

    Returns:
        Tuple of (output_files, index_references)
    """
    output_files = []
    index_refs = []

    attr_list = getattr(ctx.attr, artifact_name)
    if not attr_list:
        return (output_files, index_refs)

    # Each label's files are staged relative to its own common_dir (see
    # _find_common_directory), so 2+ labels can genuinely resolve the same
    # relative path (e.g. two "checklists" labels each exporting a top-level
    # "checklist.md"). Namespacing under each label's own <repo>/<package>/<name>
    # keeps those apart, and the staged layout -- and therefore the generated
    # HTML URLs -- the same shape whether one label is attached or several.
    for label in attr_list:
        path_prefix = _label_path(label.label) + "/"
        label_outputs, label_refs = _process_artifact_files(
            ctx,
            artifact_name,
            label,
            seen_paths,
            errors,
            path_prefix = path_prefix,
        )
        output_files.extend(label_outputs)
        index_refs.extend(label_refs)

    return (output_files, index_refs)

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
                _label_string(dep.label),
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
    seen_paths = {}
    staging_errors = []
    if unit_info.unit_design:
        doc_files = _filter_doc_files(unit_info.unit_design.to_list())

        if doc_files:
            common_dir = _find_common_directory(doc_files)

            for f in doc_files:
                if _is_document_file(f):
                    # ".inc" keeps Sphinx from building the fragment as a page of its own.
                    staged_path = _compute_relative_path(f, common_dir) + ".inc"
                else:
                    # Included fragments resolve .. uml:: and .. image:: paths
                    # against the unit page, so assets are staged beside it.
                    staged_path = f.basename

                if _check_staged_path(seen_paths, unit_dir + "/" + staged_path, f.short_path, staging_errors):
                    continue
                design_files.append(_create_artifact_symlink(ctx, unit_dir, f, staged_path))

                if _is_document_file(f):
                    design_include_lines.append(".. include:: " + staged_path)
                    if f.extension == "md":
                        design_include_lines.append("   :parser: myst_parser.sphinx_")
                    design_include_lines.append("")

    if staging_errors:
        fail("unit {}: {}".format(unit_target.label, "; ".join(staging_errors)))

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
    comp_info = comp_target[ComponentInfo]

    # Create RST file for this component
    comp_dir = "components/" + comp_path
    comp_rst = ctx.actions.declare_file(ctx.label.name + "/" + comp_dir + "/index.rst")

    # Collect requirements files from SphinxSourcesInfo (ComponentInfo.requirements holds
    # only lobster traceability files; Sphinx docs are carried via SphinxSourcesInfo)
    req_files = []
    req_refs = []
    if SphinxSourcesInfo in comp_target:
        doc_files = _filter_doc_files(comp_target[SphinxSourcesInfo].srcs.to_list())

        if doc_files:
            # Find common directory
            common_dir = _find_common_directory(doc_files)

            for f in doc_files:
                relative_path = _compute_relative_path(f, common_dir)
                output_file = _create_artifact_symlink(
                    ctx,
                    comp_dir + "/requirements",
                    f,
                    relative_path,
                )
                req_files.append(output_file)

                if _is_document_file(f):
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

def _validation_input_bundle(arch_json, diagram_fbs, link_diagrams):
    return {
        "architecture": arch_json.path,
        "component_diagrams": [f.path for f in diagram_fbs.static],
        "link_diagrams": [f.path for f in link_diagrams],
        "sequence_diagrams": [f.path for f in diagram_fbs.dynamic],
    }

def _run_validation(ctx, arch_json, diagram_fbs):
    """Run the dependable-element validation profile.

    Args:
        ctx: Rule context
        arch_json: The architecture JSON File object (already declared and written)
        diagram_fbs: Struct from _collect_diagram_fbs.
    Returns:
        validation_log File object
    """

    return run_validation(
        ctx = ctx,
        validation_cli = ctx.executable._validation_cli,
        profile = PROFILES.DEPENDABLE_ELEMENT,
        input_bundle = _validation_input_bundle(arch_json, diagram_fbs, []),
        inputs = [arch_json] + diagram_fbs.static + diagram_fbs.dynamic,
        mnemonic = "DependableElementValidate",
        maturity = ctx.attr.maturity,
        log_level = get_log_level(ctx),
    )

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
    """Write diagram_links.json; findings are reported by _run_validation."""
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

def _run_trlc_checks(ctx):
    """Run the plugin checks that need the requirements of all levels in one TRLC run.

    Args:
        ctx: Rule context

    Returns:
        Struct with file and name fields describing the log entry, or None when
        no TRLC sources are available.
    """
    trlc_files = []
    for req_target in ctx.attr.requirements:
        if TrlcProviderInfo in req_target:
            trlc_info = req_target[TrlcProviderInfo]
            trlc_files.extend([trlc_info.spec, trlc_info.reqs, trlc_info.deps])
    for comp_target in ctx.attr.components:
        if ComponentInfo in comp_target:
            trlc_files.append(comp_target[ComponentInfo].requirements_trlc)
    all_trlc_files = depset(transitive = trlc_files)
    if not all_trlc_files.to_list():
        return None

    package_name = ctx.label.package.replace("/", "_")
    log = ctx.actions.declare_file(ctx.label.name + "/trlc_checks.log")
    args = ctx.actions.args()
    args.add("--no-lint")
    args.add("--brief")
    args.add("--log", log)
    args.add_all(ctx.attr._trlc_checks, before_each = "--check")
    if ctx.attr.maturity == "development":
        args.add("--warn-only")
    args.add_all(all_trlc_files)
    ctx.actions.run(
        inputs = all_trlc_files,
        outputs = [log],
        executable = ctx.executable._trlc_check_runner,
        arguments = [args],
        progress_message = "Checking TRLC requirements: {}".format(ctx.label.name),
        mnemonic = "TrlcChecks",
    )
    return struct(
        file = log,
        name = "trlc_checks.{}{}.log".format(package_name + "." if package_name else "", ctx.label.name),
    )

def _symlink_validation_log(ctx, validation_log):
    """Expose a validation log under the dependable-element validation folder."""
    output_log = ctx.actions.declare_file(
        ctx.attr.module_name + "_validation/" + validation_log.name,
    )

    ctx.actions.symlink(
        output = output_log,
        target_file = validation_log.file,
    )

    return output_log

# ============================================================================
# Index Generation Rule Implementation
# ============================================================================

def _own_aou_targets(ctx):
    """AoU targets this element owns: the measures of its safety analyses, deduplicated by label."""
    targets = []
    seen = {}
    for da_target in ctx.attr.dependability_analysis:
        if DependabilityAnalysisInfo not in da_target:
            continue
        for aou in da_target[DependabilityAnalysisInfo].aou_targets:
            if aou.label not in seen:
                seen[aou.label] = True
                targets.append(aou)
    return targets

def _cond_names(*conditioned_names):
    """Flatten (condition, level_name) pairs into a name list, dropping false conditions.

    Reduces the `(["X"] if cond else []) + (["Y"] if cond2 else [])`
    repetition used to build `trace_to`/`requires` level-name lists below to
    a flat, readable argument list.
    """
    return [name for condition, name in conditioned_names if condition]

def _apply_certification_violations(maturity, violations):
    """Apply the caller-owned maturity policy to one validation phase."""
    if not violations:
        return

    if maturity == "development":
        for violation in violations:
            print("WARNING: " + violation)
    else:
        fail("\n".join(violations))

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

    # Accumulates declared_relative_path -> source label across every
    # artifact section below, so two different labels staging to the same
    # relative path fail with a readable message naming both. See
    # _check_staged_path.
    seen_staged_paths = {}
    staging_errors = []

    # Process each well-known artifact type into symlinked output files and
    # toctree references for the index template.
    artifact_types = [
        "dependability_analysis",
        "checklists",
        "glossary",
    ]

    artifacts_by_type = {}
    for artifact_name in artifact_types:
        files, refs = _process_artifact_type(ctx, artifact_name, seen_paths = seen_staged_paths, errors = staging_errors)
        output_files.extend(files)
        artifacts_by_type[artifact_name] = refs

    # Own AoUs are the safety analyses' measures, namespaced like every other
    # artifact type under each target's own <repo>/<package>/<name>.
    own_aou_refs = []
    for aou_target in _own_aou_targets(ctx):
        label_files, label_refs = _process_artifact_files(
            ctx,
            "assumptions_of_use",
            aou_target,
            seen_paths = seen_staged_paths,
            errors = staging_errors,
            path_prefix = _label_path(aou_target.label) + "/",
        )
        output_files.extend(label_files)
        own_aou_refs.extend(label_refs)

    arch_refs_by_view = {view_name: [] for view_name, _ in ARCH_VIEWS}
    arch_unclassified_refs = []

    if ctx.attr.architectural_design:
        # Namespace every architectural_design label's output under its own
        # "<repo>/<package>/<name>/" subdirectory, so a dependable_element's
        # staged layout -- and therefore its generated HTML URLs -- keeps the
        # same shape however many labels are attached.
        for ad_target in ctx.attr.architectural_design:
            path_prefix = _label_path(ad_target.label) + "/"
            ad_files, view_refs, u_refs = _process_architectural_design_files(
                ctx,
                ad_target,
                seen_staged_paths,
                staging_errors,
                path_prefix = path_prefix,
            )
            output_files.extend(ad_files)
            for view_name, refs in view_refs.items():
                arch_refs_by_view[view_name].extend(refs)
            arch_unclassified_refs.extend(u_refs)

    # Collect feature_requirements refs from requirements targets that
    # carry FeatureRequirementsInfo. Namespaced under each label's own path,
    # matching the staged layout of architectural_design and every other
    # artifact type.
    feature_req_refs = []
    for req_target in ctx.attr.requirements:
        if FeatureRequirementsInfo in req_target:
            label_files, label_refs = _process_artifact_files(
                ctx,
                "feature_requirements",
                req_target,
                seen_paths = seen_staged_paths,
                errors = staging_errors,
                path_prefix = _label_path(req_target.label) + "/",
            )
            output_files.extend(label_files)
            feature_req_refs.extend(label_refs)

    # Collect assumed_system_requirements refs from requirements targets that
    # carry AssumedSystemRequirementsInfo. Namespaced the same way as
    # feature_requirements above.
    assumed_system_req_refs = []
    for req_target in ctx.attr.requirements:
        if AssumedSystemRequirementsInfo in req_target:
            label_files, label_refs = _process_artifact_files(
                ctx,
                "assumed_system_requirements",
                req_target,
                seen_paths = seen_staged_paths,
                errors = staging_errors,
                path_prefix = _label_path(req_target.label) + "/",
            )
            output_files.extend(label_files)
            assumed_system_req_refs.extend(label_refs)

    if staging_errors:
        fail("dependable_element {}: {}".format(ctx.label, "; ".join(staging_errors)))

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
    # Architecture Verification: build current-architecture JSON and run validation
    # =========================================================================

    # Collect the current architecture from all components (via aspect) and
    # write it as JSON consumed by the architecture verifier tool.
    all_components = _collect_architecture_components(ctx)

    arch_json = ctx.actions.declare_file(ctx.label.name + "/architecture.json")
    ctx.actions.write(
        output = arch_json,
        content = json.encode_indent({"components": all_components}, indent = "  "),
    )

    diagram_fbs = _collect_diagram_fbs(ctx, all_units)
    validation_logs = []
    for ad in ctx.attr.architectural_design:
        if ArchitecturalDesignInfo in ad:
            validation_logs.extend(ad[ArchitecturalDesignInfo].validation_logs)

    # Run validation; build fails automatically on non-zero exit
    validation_logs.append(_run_validation(ctx, arch_json, diagram_fbs))
    output_files.append(_run_diagram_links(ctx, arch_json, diagram_fbs))
    trlc_checks_log = _run_trlc_checks(ctx)
    if trlc_checks_log:
        validation_logs.append(trlc_checks_log)

    validation_output_files = []
    for log in validation_logs:
        validation_output_files.append(_symlink_validation_log(ctx, log))

    # Both outputs are included so validation always runs in a default build.
    # Aggregated validation logs are also exposed in the debug output group for explicit access.
    output_files.append(arch_json)
    output_files.extend(validation_output_files)

    # =========================================================================
    # Safety Certification Validation: certified scope and integrity level checks
    # =========================================================================

    # Verify that all transitive implementation dependencies are within the
    # certified scope declared for this dependable element.
    certified_scopes = depset(transitive = collected_certified_scopes).to_list()
    dependencies = depset(transitive = collected_dependent_labels).to_list()
    scope_index = build_scope_index(certified_scopes)
    _apply_certification_violations(
        ctx.attr.maturity,
        collect_scope_violations(scope_index, dependencies),
    )

    # A development unit only warns in its verdict test; it must not be part of
    # a release element.
    _apply_certification_violations(
        ctx.attr.maturity,
        [
            "Unit '{}' has maturity = \"development\" inside release dependable element '{}'.".format(unit.label, ctx.label)
            for unit in all_units.values()
            if unit[UnitInfo].maturity == "development"
        ],
    )

    # Integrity-level check: a dependable element must not depend on elements
    # with a lower integrity level than its own (D > C > B > A).
    own_rank = _INTEGRITY_LEVEL_RANK[ctx.attr.integrity_level]
    for dep in ctx.attr.processed_deps:
        if DependableElementInfo in dep:
            dep_info = dep[DependableElementInfo]
            dep_rank = _INTEGRITY_LEVEL_RANK[dep_info.integrity_level]
            if dep_rank < own_rank:
                msg = (
                    "Integrity level violation: '{}' (level {}) depends on '{}' (level {}). " +
                    "A dependable element must not depend on elements with a lower integrity level."
                ).format(ctx.label, ctx.attr.integrity_level, dep_info.label, dep_info.integrity_level)
                if ctx.attr.maturity == "development":
                    print("WARNING: " + msg)
                else:
                    fail(msg)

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
    feat_req_lobster_files = []
    asr_lobster_files = []
    for req_target in ctx.attr.requirements:
        if FeatureRequirementsInfo in req_target:
            feat_req_lobster_files.append(req_target[FeatureRequirementsInfo].srcs)
            asr_lobster_files.append(getattr(req_target[FeatureRequirementsInfo], "assumed_system_srcs", depset()))
        if AssumedSystemRequirementsInfo in req_target:
            asr_lobster_files.append(req_target[AssumedSystemRequirementsInfo].srcs)

    feat_req_lobster_depset = depset(transitive = feat_req_lobster_files)
    asr_lobster_depset = depset(transitive = asr_lobster_files)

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
        derive_gwt = {"derive_gwt_from_test_name": True} if SUPPORTS_DERIVE_GWT_FROM_TEST_NAME else {}
        gtest_lobster_file, _ = subrule_lobster_gtest(unique_test_reports(comp_test_results), **derive_gwt)
        comp_test_list = [gtest_lobster_file]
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
            content = "\n".join([f.path for f in req_files]) + "\n",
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
            content = "".join(["{}\t{}\n".format(s.spec_json.path, s.reference) for s in test_specs]),
        )

        cov_lobster = ctx.actions.declare_file(
            "{}/test_case_coverage/{}.lobster".format(ctx.label.name, comp_path),
        )

        cov_args = []
        if ctx.attr.maturity == "development":
            cov_args.append("--allow-check-failures")

        integration_inputs = []
        integration_env = {}
        if cov_info.integration_test_lobster_file:
            integration_inputs.append(cov_info.integration_test_lobster_file)
            integration_env["TEST_CASE_COVERAGE_INTEGRATION_TEST_LOBSTER"] = cov_info.integration_test_lobster_file.path

        ctx.actions.run(
            executable = ctx.executable._test_runner,
            inputs = depset(req_files + test_spec_files + integration_inputs + [gtest_lobster, cov_req_manifest, cov_spec_manifest, lock_file]),
            outputs = [cov_lobster],
            arguments = cov_args,
            env = integration_env | {
                "TEST_CASE_COVERAGE_LOBSTER_MANIFEST": cov_req_manifest.path,
                "TEST_CASE_COVERAGE_GTEST_LOBSTER": gtest_lobster.path,
                "TEST_CASE_COVERAGE_SPEC_MANIFEST": cov_spec_manifest.path,
                "TEST_CASE_COVERAGE_LOCK_FILE": lock_file.path,
                "TEST_CASE_COVERAGE_LABEL": str(comp_target.label),
                "TEST_CASE_COVERAGE_PACKAGE": "//" + comp_target.label.package,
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
            for name, files in da_info.lobster_files.items():
                merged = sa_lobster_files.setdefault(name, [])
                merged.extend([f for f in files if f not in merged])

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

    lobster_report_file = None
    lobster_html_report = None
    lobster_rst_dir = None
    lobster_files = []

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

    # Generate whenever there is at least one lobster input; individual
    # levels (e.g. Feature Requirements, Failure Modes) are all optional and
    # each one, along with any `trace to:` line pointing at it, is only
    # emitted into the config when it actually has sources (see
    # format_lobster_block). This keeps the report free of false "missing
    # reference" issues for levels a given dependable element does not use.
    has_any_lobster_input = any([
        asr_list,
        feat_req_list,
        received_aou_list,
        comp_req_list,
        comp_test_list,
        comp_integration_test_list,
        manual_analysis_files,
        coverage_lobster_files,
        comp_arch_list,
        interface_req_list,
        fm_list,
        rc_list,
        assessment_list,
        own_aou_list,
    ])

    if has_any_lobster_input:
        # Release mode enforces a strict, uniform coverage policy: every
        # LOBSTER level that acts as a *checking* source for another level's
        # coverage (i.e. declares `trace to: "<target>"`) is declared even
        # when it has no sources of its own. LOBSTER's coverage check runs
        # per checking-level: with zero items in the checking level, every
        # item in the target level is reported as a "missing down reference".
        # This is what makes a genuinely missing downstream artifact fail the
        # build instead of the trace_to edge silently disappearing when the
        # checking level's inputs happen to be empty (the exact bug this
        # rework fixes). Concretely, in release mode this applies to:
        #   * Unit Test, Test Case Coverage, Architecture
        #     -> check Component Requirements coverage
        #   * Failure Modes
        #     -> check Public API coverage
        #   * Root Causes
        #     -> check Failure Modes coverage
        #   * Root Cause Assessments
        #     -> check Root Causes and own Assumptions of Use coverage
        # The assessments reference their component requirement measures by
        # tag only; no `trace to:` edge points at Component Requirements, so
        # a component requirement needs no assessment.
        # In development mode these checking levels are omitted when empty
        # instead, keeping the in-progress report free of noise.
        #
        # Each `trace to:` target level must itself be present in the config
        # for LOBSTER to accept the edge (an edge to an absent level is an
        # "unknown tracing target" error, not a coverage failure). So a
        # target level that could otherwise be omitted (Public API) is also
        # force-emitted empty in release mode purely to remain a valid
        # target -- it does not itself become a checking level.
        strict = ctx.attr.maturity == "release"

        has_asr = bool(asr_list)
        has_feat_req = bool(feat_req_list)
        has_comp_req = bool(comp_req_list)
        has_received_aou = bool(received_aou_list)
        has_public_api = bool(interface_req_list) or strict
        has_fm = bool(fm_list) or strict
        has_rc = bool(rc_list) or strict
        has_own_aou = bool(own_aou_list)

        # Release: ASRs with no Feature/Component Requirement would pass
        # unchecked, so force-emit an empty Component Requirements level that
        # reports them as uncovered.
        asr_unchecked = strict and has_asr and not has_feat_req and not has_comp_req

        # Component tests cover a Component Requirement alternatively to unit
        # tests; without them the default per-level AND applies.
        comp_req_requires = []
        if comp_integration_test_list and has_comp_req:
            comp_req_requires = [
                _cond_names((comp_test_list or strict, "Unit Test"), (True, "Integration Test")),
            ] + [
                [level]
                for present, level in [
                    (coverage_lobster_files or strict, "Test Case Coverage"),
                    (comp_arch_list or strict, "Architecture"),
                ]
                if present
            ]

        lobster_config = ctx.actions.declare_file(ctx.label.name + "/de_traceability_config")

        ctx.actions.expand_template(
            template = ctx.file._lobster_de_template,
            output = lobster_config,
            substitutions = {
                # Target level of both Feature and Component Requirements.
                # With feature requirements present, an ASR is covered by a
                # Feature Requirement or, when derived directly, by a
                # Component Requirement.
                "{ASSUMED_SYSTEM_REQ_BLOCK}": format_lobster_block(
                    "requirements",
                    "Assumed System Requirements",
                    asr_list,
                    requires = [_cond_names(
                        (has_feat_req, "Feature Requirements"),
                        (has_comp_req, "Component Requirements"),
                    )] if has_feat_req else [],
                ),
                "{FEAT_REQ_BLOCK}": format_lobster_block(
                    "requirements",
                    "Feature Requirements",
                    feat_req_list,
                    trace_to = _cond_names((has_asr, "Assumed System Requirements")),
                ),
                # Target level: every item here must be covered, either by a
                # Component Requirement (`derived_from`), by a Manual Analysis,
                # or by being further chain-forwarded (Forwarded AoUs, below).
                # Without the `requires` override, LOBSTER would instead
                # require ALL sources to independently cover every item (its
                # default AND-across-sources behaviour for multiple `trace to:`
                # declarations), which no single AoU could ever satisfy.
                "{RECEIVED_AOU_BLOCK}": format_lobster_block(
                    "requirements",
                    "Received AoUs",
                    received_aou_list,
                    requires = [_cond_names(
                        (has_comp_req, "Component Requirements"),
                        (manual_analysis_files, "Manual Analysis"),
                        (forwarded_aou_markers_list or strict, "Forwarded AoUs"),
                    )],
                ),
                # Checking level: markers for received AoUs this element chain-
                # forwards onward instead of handling locally. Force-emitted
                # empty in release mode (when there are received AoUs) so the
                # "trace to: Received AoUs" edge stays active even without an
                # aou_forwarding.yaml -- otherwise an element that receives
                # AoUs but neither forwards nor handles any of them would have
                # no checking level at all, and the missing coverage would
                # silently pass instead of failing the build.
                "{FORWARDED_AOU_BLOCK}": format_lobster_block(
                    "requirements",
                    "Forwarded AoUs",
                    forwarded_aou_markers_list,
                    trace_to = _cond_names((has_received_aou, "Received AoUs")),
                    emit_empty = strict and has_received_aou,
                ),
                "{COMP_REQ_BLOCK}": format_lobster_block(
                    "requirements",
                    "Component Requirements",
                    comp_req_list,
                    trace_to = _cond_names(
                        (has_feat_req, "Feature Requirements"),
                        (has_asr, "Assumed System Requirements"),
                        (has_received_aou and not asr_unchecked, "Received AoUs"),
                    ),
                    emit_empty = asr_unchecked,
                    requires = comp_req_requires,
                ),
                "{UNIT_TEST_BLOCK}": format_lobster_block(
                    "activity",
                    "Unit Test",
                    comp_test_list,
                    trace_to = _cond_names((has_comp_req, "Component Requirements")),
                    emit_empty = strict,
                ),
                "{INTEGRATION_TEST_BLOCK}": format_lobster_block(
                    "activity",
                    "Integration Test",
                    comp_integration_test_list,
                    trace_to = _cond_names((has_comp_req, "Component Requirements")),
                ),
                "{COVERAGE_BLOCK}": format_lobster_block(
                    "activity",
                    "Test Case Coverage",
                    coverage_lobster_files,
                    trace_to = _cond_names((has_comp_req, "Component Requirements")),
                    emit_empty = strict,
                ),
                "{MANUAL_ANALYSIS_BLOCK}": format_lobster_block(
                    "activity",
                    "Manual Analysis",
                    manual_analysis_files,
                    trace_to = _cond_names(
                        (has_received_aou, "Received AoUs"),
                    ),
                ),
                "{ARCH_BLOCK}": format_lobster_block(
                    "implementation",
                    "Architecture",
                    comp_arch_list,
                    trace_to = _cond_names((has_comp_req, "Component Requirements")),
                    emit_empty = strict,
                ),
                "{PUBLIC_API_BLOCK}": format_lobster_block(
                    "requirements",
                    "Public API",
                    interface_req_list,
                    emit_empty = strict,
                ),
                "{FM_BLOCK}": format_lobster_block(
                    "requirements",
                    "Failure Modes",
                    fm_list,
                    trace_to = _cond_names((has_public_api, "Public API")),
                    emit_empty = strict,
                ),
                "{RC_BLOCK}": format_lobster_block(
                    "activity",
                    "Root Causes",
                    rc_list,
                    trace_to = _cond_names((has_fm, "Failure Modes")),
                    emit_empty = strict,
                ),
                # Target level: every own AoU must be a measure of an assessment.
                "{OWN_AOU_BLOCK}": format_lobster_block(
                    "requirements",
                    "Assumptions of Use",
                    own_aou_list,
                ),
                # Checking level: lobster rejects a forward `trace to`, so
                # lobster_de.conf.tpl declares its target levels first.
                "{ASSESSMENT_BLOCK}": format_lobster_block(
                    "requirements",
                    "Root Cause Assessments",
                    assessment_list,
                    trace_to = _cond_names(
                        (has_rc, "Root Causes"),
                        (has_own_aou, "Assumptions of Use"),
                    ),
                    emit_empty = strict,
                ),
            },
        )

        all_lobster_inputs = asr_list + feat_req_list + comp_req_list + comp_arch_list + comp_test_list + comp_integration_test_list + interface_req_list + fm_list + rc_list + assessment_list + own_aou_list + received_aou_list + forwarded_aou_markers_list + coverage_lobster_files + manual_analysis_files
        lobster_report_file = subrule_lobster_report(all_lobster_inputs, lobster_config)
        lobster_files = [lobster_config, lobster_report_file]

        # The HTML report is a standalone convenience artifact: nothing else
        # in the build consumes it (Sphinx renders the RST report below), so
        # it is only produced when explicitly requested.
        if ctx.attr.generate_html_report:
            lobster_html_report = subrule_lobster_html_report(lobster_report_file)
            lobster_files.append(lobster_html_report)

        # Generate multi-page RST report inside the index subdirectory so that
        # Sphinx (which uses {label.name}/index.rst's parent as srcdir) can
        # resolve the toctree entry "traceability_report/index" without ../.
        lobster_rst_dir = ctx.actions.declare_directory(
            ctx.label.name + "/traceability_report",
        )

        source_root = ctx.var.get("LOBSTER_SOURCE_ROOT", "")
        if not source_root:
            package = ctx.label.package
            package_depth = len(package.split("/")) if package else 0
            source_root = "/".join([".." for _ in range(package_depth + 2)]) + "/"
        rst_args = ctx.actions.args()
        rst_args.add(lobster_report_file.path)
        rst_args.add_all(["--out-dir", lobster_rst_dir.path])
        rst_args.add_all(["--source-root", source_root])
        ctx.actions.run(
            executable = ctx.executable._lobster_rst_report,
            inputs = [lobster_report_file],
            outputs = [lobster_rst_dir],
            arguments = [rst_args],
            env = {"GRAPHVIZ_DOT": ctx.executable._graphviz.path},
            tools = [ctx.attr._graphviz.files_to_run],
            progress_message = "lobster-rst-report (pages) {}".format(ctx.label.name),
        )

        lobster_files.append(lobster_rst_dir)
        output_files.extend(lobster_files)

    # Now that lobster_rst_dir's final value is known, finish the Traceability
    # section page and render index.rst. This must come after the lobster
    # block above so the toctree entry is added if and only if
    # traceability_report/index.rst actually gets generated.
    traceability_entries = (
        ["traceability_report/index"] if lobster_rst_dir != None else []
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
            label = ctx.label,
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
        OutputGroupInfo(debug = depset(validation_output_files)),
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
            doc = "Dependencies on other dependable element modules (submodules).",
        ),
        "aou_forwarding": attr.label(
            allow_single_file = [".yaml", ".yml"],
            default = None,
            doc = "Optional YAML file listing received AoU IDs to further-forward to this element's own dependees. Only needed for chain-forwarding.",
        ),
        "integrity_level": attr.string(
            mandatory = True,
            values = _INTEGRITY_LEVELS,
            doc = "Integrity level of the dependable element. Allowed values: 'A', 'B', 'C', 'D' (D > C > B > A).",
        ),
        "maturity": attr.string(
            default = "release",
            values = ["release", "development"],
            doc = "Maturity level of the dependable element. 'release' (default) treats certified scope violations as errors; 'development' emits warnings and continues.",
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
        "_trlc_check_runner": attr.label(
            default = Label("//bazel/rules/rules_score:trlc_check_runner"),
            executable = True,
            cfg = "exec",
            doc = "trlc CLI with plugin checks over the requirements of all levels; maturity controls error vs. warning.",
        ),
        "_trlc_checks": attr.string_list(
            default = [
                "trlc_checks.asil_coverage_check",
                "trlc_checks.version_pin_check",
            ],
            doc = "Plugin modules (check(symbols, mh)) the trlc_check_runner runs, each passed as --check.",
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
    it is the actual cross-element provider surface. A dependable_element's
    `deps` on another dependable_element resolve to that element's
    `<dep>_index` target (see `processed_deps` below), because ForwardedAoUInfo,
    CertifiedScope and DependableElementLobsterInfo are only returned here, not
    by the public `<name>` target.
    """,
    attrs = _dependable_element_index_attrs(),
    subrules = [subrule_lobster_gtest, subrule_lobster_report, subrule_lobster_html_report],
)

# ============================================================================
# Main Dependable Element Rule (test)
# ============================================================================

def _dependable_element_impl(ctx):
    """Implementation for the main dependable_element test rule.

    * Forwards SphinxModuleInfo / SphinxNeedsInfo so other modules can use
      this target directly as a Sphinx dependency.
    * Forwards CertifiedScope and DependableElementInfo for safety checks.
    * Builds a test executable that runs lobster-ci-report on the
      pre-built lobster JSON report, so ``bazel test <name>`` validates
      traceability.
    """
    sphinx_dep = ctx.attr.sphinx_module_dep
    index_dep = ctx.attr.index_dep

    # --- Lobster traceability test executable --------------------------------
    lobster_info = index_dep[DependableElementLobsterInfo]
    test_executable = ctx.actions.declare_file(ctx.label.name + "_lobster_test")

    if lobster_info.lobster_report != None:
        if ctx.attr.maturity == "development":
            # Development mode: report traceability issues without failing the
            # build, matching the certified-scope / validation warning pattern
            # used elsewhere in this rule.
            command = "{ci} {report} || echo 'WARNING: lobster traceability check failed (maturity=development)'".format(
                ci = ctx.executable._lobster_ci_report.short_path,
                report = lobster_info.lobster_report.short_path,
            )
        else:
            command = "set -o pipefail; {ci} {report}".format(
                ci = ctx.executable._lobster_ci_report.short_path,
                report = lobster_info.lobster_report.short_path,
            )
        runfiles = ctx.runfiles(
            files = [ctx.executable._lobster_ci_report, lobster_info.lobster_report],
        ).merge(ctx.attr._lobster_ci_report[DefaultInfo].default_runfiles)
    else:
        command = "exit 0"
        runfiles = ctx.runfiles()

    ctx.actions.write(
        output = test_executable,
        content = command,
        is_executable = True,
    )

    # Compose default outputs: the lobster JSON report (plus the HTML report
    # when generate_html_report is enabled) and the Sphinx HTML documentation.
    # Intermediate files from the index (RST sources, lobster config, etc.)
    # are intentionally excluded.
    lobster_default_files = []
    if lobster_info.lobster_report:
        lobster_default_files.append(lobster_info.lobster_report)
    if lobster_info.lobster_html_report:
        lobster_default_files.append(lobster_info.lobster_html_report)

    # Architecture validation logs: built with "<name>" but kept out of the
    # index sphinx_module srcs, so modules merging "<name>_doc" don't re-run them.
    validation_files = index_dep[OutputGroupInfo].debug.to_list()

    return [
        # DefaultInfo: lobster report file(s) + Sphinx HTML docs so that
        # ``bazel build <name>`` produces exactly the final user-facing outputs.
        DefaultInfo(
            executable = test_executable,
            files = depset(
                lobster_default_files + validation_files,
                transitive = [sphinx_dep[DefaultInfo].files],
            ),
            runfiles = runfiles,
        ),
        # Sphinx docs providers: forwarded from sphinx_module so callers can use
        # <name> directly as a Sphinx dependency
        sphinx_dep[SphinxModuleInfo],
        # Safety providers: forwarded from index for certification scope and
        # integrity-level checks by parent dependable elements
        index_dep[CertifiedScope],
        index_dep[DependableElementInfo],
    ] + ([sphinx_dep[SphinxNeedsInfo]] if SphinxNeedsInfo in sphinx_dep else [])

_dependable_element_test = rule(
    implementation = _dependable_element_impl,
    doc = """Main dependable element target.

    Wraps the sphinx_module and exposes a lobster traceability test.
    Running ``bazel test <name>`` executes lobster-ci-report to verify
    that all traceability links are satisfied.
    """,
    attrs = {
        "index_dep": attr.label(
            mandatory = True,
            doc = "The <name>_index target generated by _dependable_element_index.",
        ),
        "sphinx_module_dep": attr.label(
            mandatory = True,
            doc = "The <name>_doc sphinx_module target providing SphinxModuleInfo.",
        ),
        "maturity": attr.string(
            default = "release",
            values = ["release", "development"],
            doc = "Maturity level of the dependable element. 'release' (default) fails ``bazel test`` when traceability links are missing; 'development' emits a warning and continues.",
        ),
        "_lobster_ci_report": attr.label(
            default = Label("@lobster//:lobster-ci-report"),
            executable = True,
            cfg = "exec",
            doc = "Lobster CI report tool used to validate traceability at test time.",
        ),
    },
    test = True,
)

# ============================================================================
# Public Macro
# ============================================================================
# lobster-trace: Tools.ArchitectureModelingDependableElement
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

    Args:
        name: The name of the dependable element. Used as the base name for
            all generated targets.
        requirements: List of labels to requirements targets (component_requirements,
            feature_requirements, etc.) that define functional and safety requirements.
        architectural_design: List of labels to architectural_design targets that
            describe the software architecture and design decisions.
        dependability_analysis: List of labels to dependability_analysis targets
            containing safety analysis results (FMEA, FMEDA, FTA, DFA, etc.).
            The AoUs the element exposes to its dependees are the `safety_measures`
            of their safety_analysis targets.
        components: List of labels to component and/or unit targets that implement
            this dependable element.
        tests: List of labels to Bazel test targets that verify the dependable
            element at the system level (integration tests, system tests).
        integrity_level: Integrity level of the dependable element. Allowed values:
            'A', 'B', 'C', 'D' (D > C > B > A). A dependable element must not
            depend on elements with a lower integrity level than its own.
        checklists: Optional list of labels to .rst or .md files containing
            safety checklists and verification documents.
        manual_analysis: Optional manual analysis targets whose LOBSTER evidence
            traces directly to received AoUs in the aggregated report.
            Every LobsterProvider input must also be exported in DefaultInfo.files;
            evidence available only through runfiles is not supported.
        glossary: Optional list of labels to .rst files containing
            terminology and definitions for the dependable element.
        deps: Optional list of other module targets this element depends on.
            Cross-references will work automatically.
        aou_forwarding: Optional label to a YAML file listing received AoU IDs
            to further-forward to this element's own dependees. Only needed for
            chain-forwarding received AoUs that this element cannot handle.
        maturity: 'release' (default) fails the build/test on certified-scope,
            architecture-consistency, ASIL-coverage, or traceability violations. 'development'
            downgrades all of these to warnings so the build/test still succeeds.
        generate_html_report: If True, additionally generate a standalone
            LOBSTER HTML traceability report. Off by default: it is not
            consumed anywhere (Sphinx renders the multi-page RST report
            instead) and only adds a build action.
        testonly: If True, only testonly targets can depend on this target.
        docs_prefix: Prefix under which the generated `<name>_rst` sphinx_docs_library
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
        allow_persistent_workers: (experimental) If True, the `<name>_doc` HTML Sphinx
            build may run as a Bazel persistent worker. Off by default: removed source
            pages can survive as stale output across worker-reused builds. See
            `sphinx_module.allow_persistent_workers`.

    Generated Targets:
        <name>_index: Generates index.rst and copies artifacts. Also the actual
            cross-element provider API — ForwardedAoUInfo, CertifiedScope and
            DependableElementLobsterInfo are only exposed here, so a sibling
            dependable_element's `deps` are resolved against `<dep>_index`
            (see `processed_deps`), not against `<dep>` itself.
        <name>: Main dependable element target (sphinx_module) with HTML documentation
        <name>.serve: Alias to <name>_doc.serve, a binary that locally serves
            <name>'s HTML output for previewing docs during development
            (`bazel run //:<name>.serve`).
        <name>_needs: Sphinx-needs JSON target (created by sphinx_module for cross-referencing)

    """

    processed_deps = []
    for dep in deps:
        processed_deps.append("{}_index".format(dep))

    # Step 1: Generate index.rst and collect all artifacts
    # Note: validation runs as a subrule within the index generation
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
        processed_deps = processed_deps,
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
        deps = [d + _DOC_TARGET_SUFFIX for d in deps],
        allow_persistent_workers = allow_persistent_workers,
        testonly = testonly,
        **kwargs
    )

    # Step 3: Create the main <name> target:
    # - is a test rule (bazel test <name> runs the lobster check)
    # - forwards SphinxModuleInfo / SphinxNeedsInfo so callers can use it as a
    #   sphinx dependency without knowing about the internal _doc split
    _dependable_element_test(
        name = name,
        index_dep = ":" + name + "_index",
        sphinx_module_dep = ":" + name + "_doc",
        maturity = maturity,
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
        tags = ["manual"],
        testonly = testonly,
        visibility = kwargs.get("visibility"),
    )
