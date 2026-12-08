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
                            assessments, and root cause FTA diagrams).
  * **security_analysis** – security analysis rule targets (placeholder,
                            optional).

The ``dependability_analysis`` is not a test: it builds the aggregated pages and a
lobster report over Public API <- Failure Modes <- Root Causes.  The diagram and
TRLC checks are tests of the ``safety_analysis`` targets; the traceability,
including the assessments, is tested by the ``dependable_element``.
"""

load("@lobster//:lobster.bzl", "subrule_lobster_html_report", "subrule_lobster_report")
load("//bazel/rules/rules_score:providers.bzl", "AnalysisInfo", "ArchitecturalDesignInfo", "DependabilityAnalysisInfo", "SafetyAnalysisInfo", "SafetyAnalysisProviderInfo", "SphinxSourcesInfo")
load("//bazel/rules/rules_score/private:collect.bzl", "merge_file_lists_by_name", "unique_by_label")
load("//bazel/rules/rules_score/private:lobster_config.bzl", "MERGE_LOBSTER_ITEMS_ATTR", "merge_lobster_files")
load("//bazel/rules/rules_score/private:lobster_report.bzl", "build_lobster_report")
load("//bazel/rules/rules_score/private:maturity.bzl", "maturity_attr")
load("//bazel/rules/rules_score/private:tags.bzl", "rules_score_tags")
load("//bazel/rules/rules_score/private:verbosity.bzl", "VERBOSITY_ATTR")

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

def _collect_safety_analysis(sa, rst_srcs_list, rst_deps_list, rst_aux_list, lobster_files):
    """Collect the artefacts of a `safety_analysis` target; see _collect_analysis_providers."""
    _collect_analysis_providers(sa, rst_srcs_list, rst_deps_list, rst_aux_list, {})
    info = sa[SafetyAnalysisInfo]
    merge_file_lists_by_name(
        lobster_files,
        {
            name: depset_files.to_list()
            for name, depset_files in [
                ("failuremodes.lobster", info.failure_mode_lobster),
                ("fta_root_causes.lobster", info.root_cause_lobster),
                ("assessments.lobster", info.assessment_lobster),
            ]
            if depset_files
        },
    )

# ============================================================================
# Private Rule Implementation
# ============================================================================

def _dependability_analysis_impl(ctx):
    """Implementation for dependability_analysis rule.

    Collects artefacts from all sub-analysis targets and generates the
    combined lobster traceability config and report.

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
        if SafetyAnalysisInfo in sa:
            _collect_safety_analysis(sa, rst_srcs_transitive, rst_deps_transitive, rst_aux_transitive, lobster_files)
            aou_targets.extend(sa[SafetyAnalysisInfo].aou_targets)
        else:
            # buildifier: disable=print
            print("{}: a safety_analysis target providing only AnalysisInfo is deprecated; use the safety_analysis rule. It will be removed in 4.0.0.".format(sa.label))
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
        lobster_files[name] = merge_lobster_files(
            ctx,
            lobster_files[name],
            "{}/{}".format(ctx.label.name, name),
        )[0]

    all_rst_srcs = depset(transitive = rst_srcs_transitive)
    all_rst_deps = depset(transitive = rst_deps_transitive)
    all_rst_aux = depset(transitive = rst_aux_transitive) if rst_aux_transitive else depset()

    # =========================================================================
    # Lobster traceability report (Public API, Failure Modes, Root Causes)
    # =========================================================================
    report_files = []

    api_lobster_files = arch_design_info.public_api_lobster_files.to_list() if arch_design_info else []

    # Files of levels without a config source of their own are report inputs only.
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
        report_files = [f for f in [lobster.report, lobster.html_report] if f]

    # =========================================================================
    # Build providers
    # =========================================================================
    all_output_files = depset(
        report_files,
        transitive = [dfa_rst_files] + safety_analysis_output_files + security_output_files,
    )

    return [
        DefaultInfo(files = all_output_files),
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

_dependability_analysis = rule(
    implementation = _dependability_analysis_impl,
    doc = "Aggregates dependability analysis sub-analyses (safety_analysis, security_analysis) " +
          "and builds the combined traceability report.",
    attrs = dict(
        {
            "safety_analysis": attr.label_list(
                providers = [[SafetyAnalysisInfo], [AnalysisInfo]],
                mandatory = False,
                doc = "safety_analysis rule targets (failure modes + assessments). A target providing only " +
                      "``AnalysisInfo`` is deprecated; removal in 4.0.0.",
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
                doc = "Deprecated, has no effect; removal in 4.0.0.",
            ),
            "_lobster_sa_template": attr.label(
                default = Label("//bazel/rules/rules_score/lobster/config:lobster_sa_template"),
                allow_single_file = True,
                doc = "Lobster config template for safety analysis traceability.",
            ),
        },
        **dict(VERBOSITY_ATTR, **MERGE_LOBSTER_ITEMS_ATTR)
    ),
    subrules = [subrule_lobster_report, subrule_lobster_html_report],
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
        maturity = None,
        **kwargs):
    """Define dependability analysis following S-CORE process guidelines.

    Aggregates up to three sub-analysis rules.

    The target is not a test.  ``bazel build`` produces the aggregated
    documentation artefacts and the lobster report over the chain
    Public API <- Failure Modes <- Root Causes.  The diagram and TRLC
    consistency checks are tests of the ``safety_analysis`` targets; the
    ``dependable_element`` tests the traceability, including the assessments
    and the AoU edge.  The Public API level is only filled when ``arch_design``
    is set.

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
        maturity: {type}`str | None` Deprecated, has no effect; removal in 4.0.0. The
            ``dependability_analysis`` is no longer a test; set the ``maturity`` of the
            ``safety_analysis`` and the ``dependable_element`` instead.
        **kwargs: {type}`dict` Common Bazel attributes, including `visibility` and `tags`.
            ``testonly`` defaults to True, as the ``safety_analysis`` targets are tests.
    """
    kwargs["tags"] = rules_score_tags(kwargs.get("tags"))

    # The safety_analysis targets are tests, hence testonly.
    kwargs.setdefault("testonly", True)
    if maturity != None:
        # buildifier: disable=print
        print("{}: dependability_analysis(maturity) is deprecated and has no effect; the target is no longer a test. Set maturity on the safety_analysis and dependable_element. It will be removed in 4.0.0.".format(native.package_relative_label(name)))
    _dependability_analysis(
        name = name,
        safety_analysis = safety_analysis,
        security_analysis = security_analysis,
        dfa = dfa,
        arch_design = arch_design,
        maturity = maturity or "release",
        **kwargs
    )
