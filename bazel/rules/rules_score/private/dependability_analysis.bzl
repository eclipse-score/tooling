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
Dependability Analysis build rules for S-CORE projects.

A dependability analysis aggregates sub-analysis rules

  * **safety_analysis**   – ``safety_analysis`` rule targets (failure modes, root cause
                            assessments, and optional root cause FTA diagrams).
  * **security_analysis** – security analysis rule targets (placeholder,
                            optional).

The traceability test runs ``lobster-ci-report`` over Public API <- Failure
Modes <- Root Causes.  Coverage of root causes by assessments is checked
in the ``dependable_element`` traceability report.
"""

load("@lobster//:lobster.bzl", "subrule_lobster_html_report", "subrule_lobster_report")
load("//bazel/rules/rules_score:providers.bzl", "AnalysisInfo", "ArchitecturalDesignInfo", "DependabilityAnalysisInfo", "SafetyAnalysisProviderInfo", "SphinxSourcesInfo")
load("//bazel/rules/rules_score/private:collect.bzl", "merge_file_lists_by_name", "unique_by_label")
load("//bazel/rules/rules_score/private:lobster_config.bzl", "MERGE_LOBSTER_ITEMS_ATTR", "merge_lobster_files")
load("//bazel/rules/rules_score/private:lobster_report.bzl", "LOBSTER_CI_ATTR", "build_lobster_report")
load("//bazel/rules/rules_score/private:maturity.bzl", "maturity_attr")
load("//bazel/rules/rules_score/private:tags.bzl", "rules_score_tags")
load("//bazel/rules/rules_score/private:verbosity.bzl", "VERBOSITY_ATTR")
load("//bazel/rules/rules_score/private:verdict.bzl", "lobster_ci_test")

# ============================================================================
# Private Helpers
# ============================================================================

def _collect_analysis_providers(sa, rst_srcs_list, rst_deps_list, rst_aux_list, lobster_files):
    """Collect analysis providers from a single sub-analysis target.

    Updates the provided lists/dicts in-place.

    Args:
        sa:            A sub-analysis target (safety_analysis or security).
        rst_srcs_list: List of depsets to extend with SphinxSourcesInfo.srcs.
        rst_deps_list: List of depsets to extend with SphinxSourcesInfo.deps.
        rst_aux_list:  List of depsets to extend with SphinxSourcesInfo.aux_srcs.
        lobster_files: Dict to extend with AnalysisInfo.lobster_files
                       (canonical name → list of Files, without duplicates).
    """
    if SphinxSourcesInfo in sa:
        rst_srcs_list.append(sa[SphinxSourcesInfo].srcs)
        rst_deps_list.append(sa[SphinxSourcesInfo].deps)
        if sa[SphinxSourcesInfo].aux_srcs:
            rst_aux_list.append(sa[SphinxSourcesInfo].aux_srcs)
    if AnalysisInfo in sa:
        merge_file_lists_by_name(
            lobster_files,
            {name: [lobster_file] for name, lobster_file in sa[AnalysisInfo].lobster_files.items()},
        )

# ============================================================================
# Private Rule Implementation
# ============================================================================

def _dependability_analysis_impl(ctx):
    """Implementation for dependability_analysis rule.

    Collects artefacts from all sub-analysis targets, generates the
    combined lobster traceability config and report, and creates a
    lobster-ci-report test executable.

    Args:
        ctx: Rule context.

    Returns:
        List of providers: DefaultInfo, DependabilityAnalysisInfo,
        SphinxSourcesInfo.
    """
    dfa_rst_files = depset(ctx.files.dfa)

    arch_design_info = None
    if ctx.attr.arch_design and ArchitecturalDesignInfo in ctx.attr.arch_design:
        arch_design_info = ctx.attr.arch_design[ArchitecturalDesignInfo]

    rst_srcs_transitive = [dfa_rst_files]
    rst_deps_transitive = [dfa_rst_files]
    rst_aux_transitive = []
    lobster_files = {}  # canonical name → list of Files, merged from all sub-analyses
    aou_targets = []

    # -------------------------------------------------------------------------
    # Collect from safety_analysis targets
    # -------------------------------------------------------------------------
    safety_analysis_output_files = []
    for sa in ctx.attr.safety_analysis:
        safety_analysis_output_files.append(sa[DefaultInfo].files)
        _collect_analysis_providers(sa, rst_srcs_transitive, rst_deps_transitive, rst_aux_transitive, lobster_files)
        if SafetyAnalysisProviderInfo in sa:
            aou_targets.extend(sa[SafetyAnalysisProviderInfo].aou_targets)

    # -------------------------------------------------------------------------
    # Collect from security_analysis targets
    # -------------------------------------------------------------------------
    security_output_files = []
    for sa in ctx.attr.security_analysis:
        security_output_files.append(sa[DefaultInfo].files)
        _collect_analysis_providers(sa, rst_srcs_transitive, rst_deps_transitive, rst_aux_transitive, lobster_files)

    aou_targets = unique_by_label(aou_targets)

    # arch_design files are handled separately by dependable_element via its
    # architectural_design attribute, so they are not included in this rule's
    # sphinx deps to avoid orphan warnings.

    # Safety analyses sharing a measure each carry its item; keep it once.
    for name in list(lobster_files.keys()):
        lobster_files[name], _ = merge_lobster_files(
            ctx,
            lobster_files[name],
            "{}/{}".format(ctx.label.name, name),
        )

    all_rst_srcs = depset(transitive = rst_srcs_transitive)
    all_rst_deps = depset(transitive = rst_deps_transitive)
    all_rst_aux = depset(transitive = rst_aux_transitive) if rst_aux_transitive else depset()

    # =========================================================================
    # Lobster traceability report (Public API, Failure Modes, Root Causes)
    # =========================================================================
    lobster_report_file = None
    report_files = []

    api_lobster_files = arch_design_info.public_api_lobster_files.to_list() if arch_design_info else []

    # Files of levels without a config source of their own (e.g. assessments) are report inputs only.
    config_lobster_names = ["failuremodes.lobster", "fta_root_causes.lobster"]
    other_lobster_files = [f for name, files in lobster_files.items() if name not in config_lobster_names for f in files]
    sources = {
        "{PUBLIC_API_SOURCES}": api_lobster_files,
        "{FM_SOURCES}": lobster_files.get("failuremodes.lobster", []),
        "{RC_SOURCES}": lobster_files.get("fta_root_causes.lobster", []),
    }
    if api_lobster_files or any(lobster_files.values()):
        lobster = build_lobster_report(
            ctx,
            config_name = "{}/traceability_config".format(ctx.label.name),
            template = ctx.file._lobster_sa_template,
            sources = sources,
            inputs = other_lobster_files,
        )
        lobster_report_file = lobster.report
        report_files = [f for f in [lobster.report, lobster.html_report] if f]

    # =========================================================================
    # Test executable (lobster-ci-report)
    # =========================================================================
    ci_test = lobster_ci_test(
        ctx,
        lobster_report_file,
        ctx.attr.maturity,
        "{}_lobster_ci_test_executable".format(ctx.attr.name),
    )
    test_executable = ci_test.executable
    runfiles = ci_test.runfiles

    # =========================================================================
    # Build providers
    # =========================================================================
    all_output_files = depset(
        report_files,
        transitive = [dfa_rst_files] + safety_analysis_output_files + security_output_files,
    )

    return [
        DefaultInfo(
            runfiles = runfiles,
            files = all_output_files,
            executable = test_executable,
        ),
        DependabilityAnalysisInfo(
            safety_analysis = depset(transitive = safety_analysis_output_files),
            security_analysis = depset(transitive = security_output_files),
            dfa = dfa_rst_files,
            arch_design = arch_design_info,
            name = ctx.label.name,
            lobster_files = lobster_files,
            aou_targets = aou_targets,
            maturity = ctx.attr.maturity,
        ),
        SphinxSourcesInfo(
            srcs = all_rst_srcs,
            deps = all_rst_deps,
            aux_srcs = all_rst_aux,
        ),
    ]

# ============================================================================
# Rule Definition
# ============================================================================

_dependability_analysis_test = rule(
    implementation = _dependability_analysis_impl,
    doc = "Aggregates dependability analysis sub-analyses (safety_analysis, security_analysis) " +
          "and validates the combined traceability chain via lobster-ci-report.",
    attrs = dict(
        {
            "safety_analysis": attr.label_list(
                providers = [AnalysisInfo],
                mandatory = False,
                doc = "safety_analysis rule targets (failure modes + assessments).",
            ),
            "security_analysis": attr.label_list(
                providers = [AnalysisInfo],
                mandatory = False,
                doc = "Security analysis rule targets (placeholder -- not yet implemented).",
            ),
            "dfa": attr.label_list(
                allow_files = [".rst", ".md"],
                mandatory = False,
                doc = "Dependent Failure Analysis (DFA) documentation (placeholder).",
            ),
            "arch_design": attr.label(
                providers = [ArchitecturalDesignInfo],
                mandatory = False,
                doc = "Reference to architectural_design target for interface tracing.",
            ),
            "maturity": maturity_attr(
                doc = "Maturity level of the dependability analysis. 'release' (default) fails `bazel test` when traceability links are missing; 'development' emits a warning and continues.",
            ),
            "_lobster_sa_template": attr.label(
                default = Label("//bazel/rules/rules_score/lobster/config:lobster_sa_template"),
                allow_single_file = True,
                doc = "Lobster config template for safety analysis traceability.",
            ),
        },
        **dict(VERBOSITY_ATTR, **dict(MERGE_LOBSTER_ITEMS_ATTR, **LOBSTER_CI_ATTR))
    ),
    subrules = [subrule_lobster_report, subrule_lobster_html_report],
    test = True,
)

# ============================================================================
# Public Macro
# ============================================================================

def dependability_analysis(
        name,
        safety_analysis = [],
        security_analysis = [],
        dfa = [],
        arch_design = None,
        maturity = "release",
        **kwargs):
    """Define dependability analysis following S-CORE process guidelines.

    Aggregates up to three sub-analysis rules and validates the combined
    traceability chain (Public API <- Failure Modes <- Root Causes) via
    ``lobster-ci-report``.  Coverage of root causes by assessments is checked by
    the ``dependable_element`` traceability report.

    The target is a Bazel **test rule**.  During ``bazel build`` it produces
    aggregated documentation artefacts and the lobster traceability report.
    During ``bazel test`` it runs ``lobster-ci-report`` to validate the chain.

    Example:

    ```starlark
    dependability_analysis(name = "my_da", safety_analysis = [":my_safety_analysis"])
    ```

    Args:
        name: {type}`str` The name of the dependability analysis target.
        safety_analysis: {type}`list[label]` Optional list of ``safety_analysis`` rule target labels.
            Use one per ``dependability_analysis`` to avoid page name collisions.
        security_analysis: {type}`list[label]` Optional list of security analysis rule target
            labels (placeholder -- not yet implemented).
        dfa: {type}`list[label]` Optional list of ``.rst``/``.md`` DFA documentation files
            (placeholder).
        arch_design: {type}`label | None` Optional ``architectural_design`` target supplying public API
            items for traceability validation.
        maturity: {type}`str` 'release' (default) fails ``bazel test`` when traceability
            links are missing; 'development' emits a warning and continues.
        **kwargs: {type}`dict` Common Bazel attributes, including `visibility` and `tags`.
    """
    kwargs["tags"] = rules_score_tags(kwargs.get("tags"))
    _dependability_analysis_test(
        name = name,
        safety_analysis = safety_analysis,
        security_analysis = security_analysis,
        dfa = dfa,
        arch_design = arch_design,
        maturity = maturity,
        **kwargs
    )
