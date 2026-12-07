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

"""Dependable-element traceability report assembly."""

load("//bazel/rules/rules_score/private:lobster_config.bzl", "format_lobster_block")
load("//bazel/rules/rules_score/private:lobster_report.bzl", "build_lobster_report")
load("//bazel/rules/rules_score/private:maturity.bzl", "is_development")

# Sphinx toctree entry `<RST_DIR>/index` of the dependable element index refers to this directory.
TRACEABILITY_RST_DIR = "traceability_report"

def _cond_names(*conditioned_names):
    """Flatten (condition, level_name) pairs into a name list, dropping false conditions."""
    return [name for condition, name in conditioned_names if condition]

def build_de_traceability_report(ctx, sources):
    """Builds the DE Lobster config, report, HTML and RST pages.

    Generated whenever there is at least one Lobster input. Each level, and any
    `trace to:` line pointing at it, is only emitted when it has sources (see
    format_lobster_block), so levels a dependable element does not use cause no
    false "missing reference" findings.

    Args:
        ctx: Rule context of the dependable element index.
        sources: Struct with the Lobster input list of each report level.

    Returns:
        Struct with report, html_report, rst_dir (each None without inputs) and output_files.
    """
    unit_test_list = sources.unit_tests
    integration_test_list = sources.integration_tests
    coverage_list = sources.coverage
    manual_analysis_files = sources.manual_analysis

    asr_list = sources.asr
    feat_req_list = sources.feature_requirements
    received_aou_list = sources.received_aous
    comp_req_list = sources.component_requirements
    comp_arch_list = sources.architecture
    interface_req_list = sources.public_api
    fm_list = sources.failure_modes
    rc_list = sources.root_causes
    assessment_list = sources.assessments
    own_aou_list = sources.own_aous
    forwarded_aou_markers_list = sources.forwarded_aou_markers

    has_any_lobster_input = any([
        asr_list,
        feat_req_list,
        received_aou_list,
        comp_req_list,
        unit_test_list,
        integration_test_list,
        manual_analysis_files,
        coverage_list,
        comp_arch_list,
        interface_req_list,
        fm_list,
        rc_list,
        assessment_list,
        own_aou_list,
    ])

    lobster_report_file = None
    lobster_html_report = None
    lobster_rst_dir = None
    output_files = []

    if has_any_lobster_input:
        # Release mode enforces a strict, uniform coverage policy: every level
        # that checks another level's coverage (declares `trace to: "<target>"`)
        # is declared even when it has no sources. LOBSTER's coverage check runs
        # per checking level; with zero items there, every item of the target
        # level is reported as a "missing down reference". Without this, a
        # genuinely missing downstream artifact would silently drop the
        # trace_to edge instead of failing the build. In release this applies to:
        #   * Unit Test, Test Case Coverage, Architecture -> Component Requirements
        #   * Failure Modes -> Public API
        #   * Root Causes -> Failure Modes
        #   * Root Cause Assessments -> Root Causes and own Assumptions of Use
        # Assessments reference their component requirement measures by tag
        # only; no `trace to:` edge points at Component Requirements, so a
        # component requirement needs no assessment.
        # In development these checking levels are omitted when empty.
        #
        # A `trace to:` target level must itself exist in the config (an edge to
        # an absent level is an "unknown tracing target" error, not a coverage
        # failure), so Public API is also force-emitted empty in release purely
        # to stay a valid target.
        strict = not is_development(ctx.attr.maturity)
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

        # Integration tests cover a Component Requirement alternatively to unit
        # tests; without them the default per-level AND applies.
        comp_req_requires = []
        if integration_test_list and has_comp_req:
            comp_req_requires = [
                _cond_names(
                    (unit_test_list or strict, "Unit Test"),
                    (True, "Integration Test"),
                ),
            ] + [
                [level]
                for present, level in [
                    (coverage_list or strict, "Test Case Coverage"),
                    (comp_arch_list or strict, "Architecture"),
                ]
                if present
            ]

        lobster = build_lobster_report(
            ctx,
            config_name = "{}/de_traceability_config".format(ctx.label.name),
            template = ctx.file._lobster_de_template,
            inputs = [
                f
                for files in [
                    asr_list,
                    feat_req_list,
                    comp_req_list,
                    comp_arch_list,
                    unit_test_list,
                    integration_test_list,
                    interface_req_list,
                    fm_list,
                    rc_list,
                    assessment_list,
                    own_aou_list,
                    received_aou_list,
                    forwarded_aou_markers_list,
                    coverage_list,
                    manual_analysis_files,
                ]
                for f in files
            ],
            html = ctx.attr.generate_html_report,
            substitutions = {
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
                "{RECEIVED_AOU_BLOCK}": format_lobster_block(
                    "requirements",
                    "Received AoUs",
                    received_aou_list,
                    # `requires` has OR semantics inside one group, replacing
                    # LOBSTER's default AND: any handling path covers a received AoU.
                    requires = [_cond_names(
                        (has_comp_req, "Component Requirements"),
                        (manual_analysis_files, "Manual Analysis"),
                        (forwarded_aou_markers_list or strict, "Forwarded AoUs"),
                    )],
                ),
                "{FORWARDED_AOU_BLOCK}": format_lobster_block(
                    "requirements",
                    "Forwarded AoUs",
                    forwarded_aou_markers_list,
                    trace_to = _cond_names((has_received_aou, "Received AoUs")),
                    # Release: emitted empty so received AoUs lacking a forward are reported.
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
                    unit_test_list,
                    trace_to = _cond_names((has_comp_req, "Component Requirements")),
                    emit_empty = strict,
                ),
                "{INTEGRATION_TEST_BLOCK}": format_lobster_block(
                    "activity",
                    "Integration Test",
                    integration_test_list,
                    trace_to = _cond_names((has_comp_req, "Component Requirements")),
                ),
                "{COVERAGE_BLOCK}": format_lobster_block(
                    "activity",
                    "Test Case Coverage",
                    coverage_list,
                    trace_to = _cond_names((has_comp_req, "Component Requirements")),
                    emit_empty = strict,
                ),
                "{MANUAL_ANALYSIS_BLOCK}": format_lobster_block(
                    "activity",
                    "Manual Analysis",
                    manual_analysis_files,
                    trace_to = _cond_names((has_received_aou, "Received AoUs")),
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
                "{OWN_AOU_BLOCK}": format_lobster_block(
                    "requirements",
                    "Assumptions of Use",
                    own_aou_list,
                ),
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
        lobster_report_file = lobster.report
        lobster_html_report = lobster.html_report
        output_files.extend([lobster.config, lobster_report_file])
        if lobster_html_report:
            output_files.append(lobster_html_report)

        # RST pages live under the Sphinx srcdir, referenced by the index toctree.
        lobster_rst_dir = ctx.actions.declare_directory(
            "{}/{}".format(ctx.label.name, TRACEABILITY_RST_DIR),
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
        output_files.append(lobster_rst_dir)

    return struct(
        report = lobster_report_file,
        html_report = lobster_html_report,
        rst_dir = lobster_rst_dir,
        output_files = output_files,
    )
