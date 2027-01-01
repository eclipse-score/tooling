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
load(
    "//bazel/rules/rules_score:providers.bzl",
    "AssumedSystemRequirementsInfo",
    "CertifiedScope",
    "ComponentInfo",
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
load("//bazel/rules/rules_score/private:architecture_aspect.bzl", "collect_current_architecture_aspect")
load("//bazel/rules/rules_score/private:de_aou.bzl", "collect_aous", "own_aou_targets")
load("//bazel/rules/rules_score/private:de_architecture.bzl", "architecture_evidence", "collect_architecture_components")
load("//bazel/rules/rules_score/private:de_checks.bzl", "INTEGRITY_LEVELS")
load("//bazel/rules/rules_score/private:de_doc_staging.bzl", "stage_dependable_element")
load("//bazel/rules/rules_score/private:de_docs.bzl", "DOC_TARGET_SUFFIX", "generate_doc_pages", "write_index")
load(
    "//bazel/rules/rules_score/private:de_evidence.bzl",
    "collect_all_trlc_files",
    "collect_certification",
    "collect_coverage_files",
    "collect_traceability_sources",
    "write_structural_findings",
)
load("//bazel/rules/rules_score/private:de_hierarchy.bzl", "walk_hierarchy")
load("//bazel/rules/rules_score/private:de_traceability.bzl", "build_de_traceability_report")
load("//bazel/rules/rules_score/private:docs_layout.bzl", "TRACEABILITY_DIR")
load("//bazel/rules/rules_score/private:lobster_config.bzl", "MERGE_LOBSTER_ITEMS_ATTR")
load("//bazel/rules/rules_score/private:lobster_report.bzl", "LOBSTER_CI_ATTR", "LOBSTER_REPORT_SUBRULES")
load("//bazel/rules/rules_score/private:maturity.bzl", "is_development", "maturity_attr", "tool_flag")
load("//bazel/rules/rules_score/private:sphinx_module.bzl", "sphinx_module")
load("//bazel/rules/rules_score/private:tags.bzl", "rules_score_tags")
load("//bazel/rules/rules_score/private:validation.bzl", "PROFILES", "VALIDATION_ATTRS", "VALIDATION_TEST_ATTRS", "validation_step")
load("//bazel/rules/rules_score/private:verbosity.bzl", "VERBOSITY_ATTR", "get_log_level")
load("//bazel/rules/rules_score/private:verdict.bzl", "lobster_ci_step", "verdict_test")
load("//tools/lobster_rst_report:source_links.bzl", "SOURCE_LINK_ATTRS")

# Test-only access to the collector for architecture label-key regression tests.
dependable_element_test_helpers = struct(
    collect_architecture_components = collect_architecture_components,
)

# ============================================================================
# Index Generation Rule Implementation
# ============================================================================

_DependableElementVerdictInputsInfo = provider(
    doc = "Inputs of the dependable-element verdict test, built by `<name>_index`.",
    fields = {
        "validation_inputs": "validation_inputs.json File with runfiles-relative paths.",
        "validation_files": "List of Files referenced by validation_inputs.",
        "structural_findings": "structural_findings.txt File: one certified scope, integrity level or maturity finding per line; empty if none.",
        "trlc_files": "Depset of TRLC files of all requirement levels for the plugin checks.",
    },
)

def _dependable_element_index_impl(ctx):
    """Composes the documentation tree and collects the evidence of a dependable element.

    `DefaultInfo` holds the documentation tree below `<name>/`; the output group
    `score_index` adds the evidence files.

    Args:
        ctx: Rule context

    Returns:
        List of providers.
    """

    for comp_target in ctx.attr.components:
        if ComponentInfo not in comp_target:
            fail("dependable_element {}: {} is a unit; wrap it in a component".format(
                ctx.label.same_package_label(ctx.attr.module_name),
                comp_target.label,
            ))

    index_rst = ctx.actions.declare_file(ctx.label.name + "/index.rst")
    docs_files = [index_rst]
    evidence_files = []

    # Before staging: reports units sharing a doc path by their labels.
    hierarchy = walk_hierarchy(ctx.attr.components)

    aou_targets = own_aou_targets(ctx)
    staged = stage_dependable_element(ctx, aou_targets)
    docs_files.extend(staged.files)

    pages = generate_doc_pages(ctx, staged)
    docs_files.extend(pages.files)

    certification = collect_certification(ctx)
    structural_findings_file = write_structural_findings(ctx, hierarchy, certification)

    arch = architecture_evidence(ctx, hierarchy.units)
    docs_files.append(arch.links_json)
    evidence_files.append(arch.arch_json)

    aous = collect_aous(ctx, aou_targets)
    evidence_files.extend(aous.files)

    coverage_files = collect_coverage_files(ctx)
    traceability = collect_traceability_sources(ctx, aous, coverage_files)
    evidence_files.extend(traceability.files)

    report = build_de_traceability_report(ctx, sources = traceability.sources)
    evidence_files.extend([f for f in report.output_files if f != report.rst_dir])
    if report.rst_dir != None:
        docs_files.append(report.rst_dir)

    write_index(ctx, index_rst, pages, "{}/index".format(TRACEABILITY_DIR) if report.rst_dir != None else None)

    docs = depset(docs_files)
    return [
        DefaultInfo(files = docs),
        SphinxIndexFileInfo(index_file = index_rst),
        SphinxSourcesInfo(
            entries = ["index"],
            files = depset([struct(
                files = tuple(docs_files),
                prefix = "",
                strip_prefix = index_rst.short_path.removesuffix("index.rst"),
            )]),
            srcs = docs,
            deps = docs,
            aux_srcs = depset(),
        ),
        CertifiedScope(transitive_scopes = depset(transitive = certification.scopes)),
        DependableElementInfo(
            integrity_level = ctx.attr.integrity_level,
            label = ctx.label.same_package_label(ctx.attr.module_name),
            maturity = ctx.attr.maturity,
        ),
        DependableElementLobsterInfo(
            lobster_report = report.report,
            lobster_html_report = report.html_report,
            lobster_rst_dir = report.rst_dir,
        ),
        ForwardedAoUInfo(
            own_aou_lobster = aous.own,
            chain_forwarded_lobster = aous.chain_forwarded,
        ),
        _DependableElementVerdictInputsInfo(
            validation_inputs = arch.validation_inputs,
            validation_files = [arch.arch_json] + arch.diagram_fbs.static + arch.diagram_fbs.dynamic,
            structural_findings = structural_findings_file,
            trlc_files = collect_all_trlc_files(ctx),
        ),
        OutputGroupInfo(
            score_index = depset(evidence_files + [structural_findings_file], transitive = [docs]),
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
        "test_specification_traces": attr.label_list(
            allow_files = [".lobster"],
            default = [],
            doc = "Lobster files whose items trace to Feature Requirements.",
        ),
        "test_case_traces": attr.label_list(
            allow_files = [".lobster"],
            default = [],
            doc = "Lobster files whose items trace to Test Specifications.",
        ),
        "test_sources": attr.label_list(
            allow_files = [".py"],
            default = [],
            doc = "Python test sources. Each test case of the traceability report shows the source of its test_function, found by its trlc_spec marker.",
        ),
        "_traceability_snapshots": attr.label(
            default = Label("//bazel/rules/rules_score:traceability_pages"),
            executable = True,
            cfg = "exec",
            doc = "Adds the test sources to the traceability report pages.",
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
        "deps": attr.label_list(
            default = [],
            doc = "Dependencies on other dependable element targets.",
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
        "_lobster_rst_report": attr.label(
            default = Label("//tools/lobster_rst_report:lobster-rst-report"),
            executable = True,
            cfg = "exec",
            doc = "Lobster RST report tool for generating the multi-page Sphinx traceability report.",
        ),
        "_aou_forwarding_tool": attr.label(
            default = Label("//bazel/rules/rules_score:aou_forwarding_to_lobster"),
            executable = True,
            cfg = "exec",
            doc = "Tool for filtering received AoU lobster entries based on chain-forwarding YAML.",
        ),
    }
    attrs.update(VALIDATION_ATTRS)
    attrs.update(VERBOSITY_ATTR)
    attrs.update(MERGE_LOBSTER_ITEMS_ATTR)
    attrs.update(SOURCE_LINK_ATTRS)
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
        args = ["--brief"] +
               [arg for check in ctx.attr._trlc_checks for arg in ("--check", check)] +
               tool_flag(ctx.attr.maturity, "--warn-only") +
               [f.short_path for f in trlc_files],
    )

def _docs_library(docs, prefix):
    """Returns the `SphinxDocsLibraryInfo` placing the subtree `docs` below `prefix`."""
    entries = [
        struct(files = fileset.files, prefix = prefix + fileset.prefix, strip_prefix = fileset.strip_prefix)
        for fileset in docs.files.to_list()
    ]

    # The tree of the composer is a single fileset.
    own = entries[0]
    return SphinxDocsLibraryInfo(
        files = own.files,
        prefix = own.prefix,
        strip_prefix = own.strip_prefix,
        transitive = depset(entries),
    )

def _dependable_element_impl(ctx):
    """Build the public facade and test-phase dependable-element verdict."""
    sphinx_dep = ctx.attr.sphinx_module_dep
    index_dep = ctx.attr.index_dep
    lobster_info = index_dep[DependableElementLobsterInfo]
    verdict_inputs = index_dep[_DependableElementVerdictInputsInfo]

    steps = [
        _validation_step(ctx, verdict_inputs),
        struct(findings = verdict_inputs.structural_findings, warn_only = is_development(ctx.attr.maturity)),
    ]
    inputs = [verdict_inputs.validation_inputs] + verdict_inputs.validation_files
    trlc_files = verdict_inputs.trlc_files.to_list()
    if trlc_files:
        steps.append(_trlc_checks_step(ctx, trlc_files))
        inputs.extend(trlc_files)
    if lobster_info.lobster_report:
        steps.append(lobster_ci_step(ctx, lobster_info.lobster_report, ctx.attr.maturity))
        inputs.append(lobster_info.lobster_report)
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
        _docs_library(index_dep[SphinxSourcesInfo], ctx.attr.docs_prefix + ctx.label.name + "/"),
        OutputGroupInfo(
            rules_score_docs = sphinx_dep[DefaultInfo].files,
            rules_score_rst = index_dep[DefaultInfo].files,
            score_index = index_dep[OutputGroupInfo].score_index,
        ),
    ] + ([sphinx_dep[SphinxNeedsInfo]] if SphinxNeedsInfo in sphinx_dep else [])

_dependable_element_test = rule(
    implementation = _dependable_element_impl,
    doc = """Main dependable element target.

    Wraps the sphinx_module and exposes the dependable-element verdict test:
    ``bazel test <name>`` runs the dependable-element validation, the TRLC
    plugin checks, the structural findings (certified scope, integrity level,
    maturity) and traceability checks.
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
        "docs_prefix": attr.string(
            doc = "Prefix of the `<name>/` directory of the documentation in an embedding Sphinx build.",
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
        test_specification_traces = [],
        test_case_traces = [],
        test_sources = [],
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
      An external Sphinx build embeds the sources with `docs_library_deps = [":<name>"]`.
    - `<name>_doc`: HTML documentation.
    - `<name>_rst`: deprecated, removed in 4.0.0; embeds the sources under `<name>_index/`.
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
        docs_prefix: {type}`str` Prefix under which an external Sphinx build that lists `<name>`
            in `docs_library_deps` finds the sources: `<docs_prefix><name>/index`.
            Defaults to "docs/sphinx/" (the doc root convention used
            by the communication repo); override when consuming from a different
            directory layout (e.g. "documentation/sphinx/"). `sphinx_module`'s
            own srcs are staged with the consuming package's name stripped, so
            this prefix must be relative to that stripped source root, not the
            full Bazel package path — do not prepend the package path (e.g. NOT
            "bazel/rules/rules_score/docs/sphinx/"), or the generated RST will
            land outside the embedding build's source directory and be
            unreachable.
        test_specification_traces: {type}`list[label]` Lobster files whose items trace to
            Feature Requirements. A requirement is then covered by a component
            requirement or a test specification.
        test_case_traces: {type}`list[label]` Lobster files whose items trace to Test
            Specifications.
        test_sources: {type}`list[label]` Optional Python test sources. Each test case in the
            traceability report shows the source of its `test_function`, found among the
            tests marked `@pytest.mark.trlc_spec("<specification>@<version>")`. A missing
            function or an outdated marker fails the build.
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
        requirements = requirements,
        components = components,
        architectural_design = architectural_design,
        dependability_analysis = dependability_analysis,
        checklists = checklists,
        manual_analysis = manual_analysis,
        glossary = glossary,
        tests = tests,
        deps = deps,
        aou_forwarding = aou_forwarding,
        integrity_level = integrity_level,
        maturity = maturity,
        generate_html_report = generate_html_report,
        test_specification_traces = test_specification_traces,
        test_case_traces = test_case_traces,
        test_sources = test_sources,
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
        deps = [_label_with_target_suffix(d, DOC_TARGET_SUFFIX) for d in deps],
        sphinx_tags = ["score_standalone"],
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
        docs_prefix = docs_prefix,
        maturity = maturity,
        testonly = testonly,
        **kwargs
    )

    # Step 4: Deprecated library of the sources, embedded under `<name>_index/`.
    sphinx_docs_library(
        name = name + "_rst",
        srcs = [":" + name + "_index"],
        prefix = docs_prefix,
        deprecation = "use //{}:{} in docs_library_deps (embedded under {}/); removed in 4.0.0".format(
            native.package_name(),
            name,
            name,
        ),
        # "manual": wildcard builds do not report the deprecation.
        tags = kwargs["tags"] + ([] if "manual" in kwargs["tags"] else ["manual"]),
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
