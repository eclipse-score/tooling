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
    "UnitInfo",
)
load("//bazel/rules/rules_score/private:architecture_aspect.bzl", "collect_current_architecture_aspect")
load("//bazel/rules/rules_score/private:de_aou.bzl", "collect_aous", "own_aou_targets")
load("//bazel/rules/rules_score/private:de_architecture.bzl", "architecture_evidence", "collect_architecture_components")
load("//bazel/rules/rules_score/private:de_checks.bzl", "INTEGRITY_LEVELS")
load("//bazel/rules/rules_score/private:de_doc_staging.bzl", "stage_dependable_element")
load("//bazel/rules/rules_score/private:de_docs.bzl", "DOC_TARGET_SUFFIX", "generate_doc_pages", "render_index")
load(
    "//bazel/rules/rules_score/private:de_evidence.bzl",
    "collect_all_trlc_files",
    "collect_certification",
    "collect_traceability_sources",
    "run_coverage_checks",
    "write_structural_findings",
)
load("//bazel/rules/rules_score/private:de_hierarchy.bzl", "walk_hierarchy")
load("//bazel/rules/rules_score/private:de_traceability.bzl", "TRACEABILITY_RST_DIR", "build_de_traceability_report")
load("//bazel/rules/rules_score/private:lobster_config.bzl", "MERGE_LOBSTER_ITEMS_ATTR")
load("//bazel/rules/rules_score/private:lobster_report.bzl", "LOBSTER_CI_ATTR", "LOBSTER_REPORT_SUBRULES")
load("//bazel/rules/rules_score/private:maturity.bzl", "is_development", "maturity_attr", "tool_flag")
load("//bazel/rules/rules_score/private:sphinx_module.bzl", "sphinx_module")
load("//bazel/rules/rules_score/private:tags.bzl", "rules_score_tags")
load("//bazel/rules/rules_score/private:validation.bzl", "PROFILES", "VALIDATION_ATTRS", "VALIDATION_TEST_ATTRS", "validation_step")
load("//bazel/rules/rules_score/private:verbosity.bzl", "VERBOSITY_ATTR", "get_log_level")
load("//bazel/rules/rules_score/private:verdict.bzl", "lobster_ci_step", "verdict_test")

# Test-only access to the collector for architecture label-key regression tests.
dependable_element_test_helpers = struct(
    collect_architecture_components = collect_architecture_components,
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

    index_rst = ctx.actions.declare_file(ctx.label.name + "/index.rst")
    output_files = [index_rst]

    aou_targets = own_aou_targets(ctx)
    staged = stage_dependable_element(ctx, aou_targets)
    output_files.extend(staged.files)

    hierarchy = walk_hierarchy(ctx.attr.components)
    pages = generate_doc_pages(ctx, staged, hierarchy)
    output_files.extend(pages.files)

    certification = collect_certification(ctx)
    structural_findings_file = write_structural_findings(ctx, hierarchy, certification)

    arch = architecture_evidence(ctx, hierarchy.units)
    output_files.extend(arch.files)

    aous = collect_aous(ctx, aou_targets)
    output_files.extend(aous.files)

    coverage_files = run_coverage_checks(ctx, hierarchy.components)
    traceability = collect_traceability_sources(ctx, aous, coverage_files)
    output_files.extend(traceability.files)

    report = build_de_traceability_report(ctx, sources = traceability.sources)
    verdict_report = build_de_traceability_report(
        ctx,
        sources = traceability.sources,
        report_name = "de_verdict_traceability",
        scoped = True,
        include_rst = False,
    )
    output_files.extend(report.output_files)

    # The toctree lists the traceability page only if the report generated it.
    traceability_entries = (
        ["{}/index".format(TRACEABILITY_RST_DIR)] if report.rst_dir != None else []
    )
    output_files.extend(render_index(ctx, index_rst, pages, traceability_entries))

    return [
        DefaultInfo(files = depset(output_files)),
        SphinxIndexFileInfo(index_file = index_rst),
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
            traceability_report = verdict_report.report,
            coverage_checks = coverage_files,
        ),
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
        deps = [_label_with_target_suffix(d, DOC_TARGET_SUFFIX) for d in deps],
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
