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

The ``dependability_analysis`` is not a test: it builds the aggregated pages.
The diagram, TRLC and traceability checks are tests of the ``safety_analysis``
targets; the ``dependable_element`` tests the traceability across them.
"""

load("//bazel/rules/rules_score:providers.bzl", "AnalysisInfo", "ArchitecturalDesignInfo", "DependabilityAnalysisInfo", "SafetyAnalysisInfo", "SafetyAnalysisProviderInfo", "SphinxSourcesInfo")
load("//bazel/rules/rules_score/private:collect.bzl", "merge_file_lists_by_name", "unique_by_label")
load("//bazel/rules/rules_score/private:docs_tree.bzl", "assets_below_common_directory", "docs_of", "docs_tree", "document_entries", "filter_doc_files")
load("//bazel/rules/rules_score/private:lobster_config.bzl", "MERGE_LOBSTER_ITEMS_ATTR", "merge_lobster_files")
load("//bazel/rules/rules_score/private:maturity.bzl", "maturity_attr")
load("//bazel/rules/rules_score/private:tags.bzl", "rules_score_tags")
load("//bazel/rules/rules_score/private:verbosity.bzl", "VERBOSITY_ATTR")

# ============================================================================
# Private Helpers
# ============================================================================

def _collect_analysis_providers(sa, docs, lobster_files):
    """Collect analysis providers from a single sub-analysis target.

    Updates the provided lists/dicts in-place.

    Args:
        sa:            A sub-analysis target (safety_analysis or security).
        docs:          List to extend with the SphinxSourcesInfo of the target.
        lobster_files: Dict to extend with AnalysisInfo.lobster_files
                       (canonical name → list of Files, without duplicates).
    """
    if SphinxSourcesInfo in sa:
        docs.append(docs_of("safety_analysis", sa))
    if AnalysisInfo in sa:
        merge_file_lists_by_name(
            lobster_files,
            {name: [lobster_file] for name, lobster_file in sa[AnalysisInfo].lobster_files.items()},
        )

def _collect_safety_analysis(sa, docs, lobster_files):
    """Collect the artefacts of a `safety_analysis` target; see _collect_analysis_providers."""
    _collect_analysis_providers(sa, docs, {})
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

    Collects the artefacts of all sub-analysis targets.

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

    analysis_docs = []
    lobster_files = {}  # canonical name → list of Files, merged from all sub-analyses
    aou_targets = []
    safety_analyses = []

    # -------------------------------------------------------------------------
    # Collect from safety_analysis targets
    # -------------------------------------------------------------------------
    safety_analysis_output_files = []
    for sa in ctx.attr.safety_analysis:
        safety_analysis_output_files.append(sa[DefaultInfo].files)
        if SafetyAnalysisInfo in sa:
            _collect_safety_analysis(sa, analysis_docs, lobster_files)
            aou_targets.extend(sa[SafetyAnalysisInfo].aou_targets)
            safety_analyses.append(struct(label = sa.label, maturity = sa[SafetyAnalysisInfo].maturity))
        else:
            # buildifier: disable=print
            print("{}: a safety_analysis target providing only AnalysisInfo is deprecated; use the safety_analysis rule. It will be removed in 4.0.0.".format(sa.label))
            _collect_analysis_providers(sa, analysis_docs, lobster_files)
            if SafetyAnalysisProviderInfo in sa:
                aou_targets.extend(sa[SafetyAnalysisProviderInfo].aou_targets)

    # -------------------------------------------------------------------------
    # Collect from security_analysis targets
    # -------------------------------------------------------------------------
    security_output_files = []
    for sa in ctx.attr.security_analysis:
        security_output_files.append(sa[DefaultInfo].files)
        _collect_analysis_providers(sa, analysis_docs, lobster_files)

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

    dfa_assets = assets_below_common_directory(ctx.label, filter_doc_files(ctx.files.dfa))
    docs = docs_tree(
        ctx,
        "dependability_analysis",
        assets = dfa_assets,
        entries = document_entries("dependability_analysis", ctx.label, dfa_assets.keys()) +
                  [entry for child in analysis_docs for entry in child.entries],
        children = analysis_docs,
    )

    # =========================================================================
    # Build providers
    # =========================================================================
    all_output_files = depset(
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
            safety_analyses = safety_analyses,
            maturity = ctx.attr.maturity,
        ),
        docs.info,
    ]

# ============================================================================
# Rule Definition
# ============================================================================

_dependability_analysis = rule(
    implementation = _dependability_analysis_impl,
    doc = "Aggregates dependability analysis sub-analyses (safety_analysis, security_analysis).",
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
                doc = "Reference to the architectural_design target whose public API the dependable_element traces.",
            ),
            "maturity": maturity_attr(
                doc = "Deprecated, has no effect; removal in 4.0.0.",
            ),
        },
        **dict(VERBOSITY_ATTR, **MERGE_LOBSTER_ITEMS_ATTR)
    ),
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
    documentation artefacts.  The diagram, TRLC and traceability checks are
    tests of the ``safety_analysis`` targets; the ``dependable_element`` tests
    the traceability across them, including the AoU edge.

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
            items for the traceability of the ``dependable_element``.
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
