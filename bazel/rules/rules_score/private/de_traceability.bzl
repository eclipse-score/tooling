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

load("//bazel/rules/rules_score/private:docs_layout.bzl", "TRACEABILITY_DIR")
load("//bazel/rules/rules_score/private:lobster_config.bzl", "lobster_level")
load("//bazel/rules/rules_score/private:lobster_report.bzl", "build_lobster_report")
load("//bazel/rules/rules_score/private:maturity.bzl", "is_development")
load("//tools/lobster_rst_report:source_links.bzl", "add_source_link_args")

def _cond_names(*conditioned_names):
    """Flatten (condition, level_name) pairs into a name list, dropping false conditions."""
    return [name for condition, name in conditioned_names if condition]

def _snapshot_traceability_report(ctx, report_dir, traces, test_sources):
    """Adds the source of each test case's test function to the report pages."""
    published = ctx.actions.declare_directory("{}/{}".format(ctx.label.name, TRACEABILITY_DIR))
    args = ctx.actions.args()
    args.add("report")
    args.add_all(["--report-dir", report_dir.path, "--out-dir", published.path])
    args.add("--traces")
    args.add_all(traces)
    args.add("--sources")
    args.add_all(test_sources)
    ctx.actions.run(
        executable = ctx.executable._traceability_snapshots,
        inputs = [report_dir] + traces + test_sources,
        outputs = [published],
        arguments = [args],
        mnemonic = "SnapshotTraceability",
        progress_message = "Adding test snapshots to traceability pages {}".format(ctx.label.name),
    )
    return published

def build_de_traceability_report(ctx, sources):
    """Builds the DE Lobster config, report, HTML and RST pages.

    Generated whenever there is at least one Lobster input. Each level, and any
    `trace-to` entry pointing at it, is only emitted when it has sources (see
    lobster_level), so levels a dependable element does not use cause no false
    "missing reference" findings.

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
    test_spec_list = sources.test_specifications
    test_case_list = sources.test_cases
    test_source_list = sources.test_sources

    has_any_lobster_input = any([
        asr_list,
        feat_req_list,
        test_spec_list,
        test_case_list,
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
        # that checks another level's coverage (names it in `trace-to`)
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
        # only; no `trace-to` edge points at Component Requirements, so a
        # component requirement needs no assessment.
        # In development these checking levels are omitted when empty.
        #
        # A `trace-to` target level must itself exist in the config (an edge to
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
        has_test_spec = bool(test_spec_list)

        # A feature requirement is covered by a component requirement or a test
        # specification. Without this OR, both checking levels would have to
        # cover every requirement. Absent test specifications keep the default.
        feat_req_requires = []
        if has_test_spec:
            feat_req_requires = [_cond_names(
                (has_comp_req, "Component Requirements"),
                (True, "Test Specifications"),
            )]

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
            config_name = "{}/de_traceability_config.yaml".format(ctx.label.name),
            html = ctx.attr.generate_html_report,
            levels = [
                lobster_level(
                    "requirements",
                    "Assumed System Requirements",
                    asr_list,
                    requires = [_cond_names(
                        (has_feat_req, "Feature Requirements"),
                        (has_comp_req, "Component Requirements"),
                    )] if has_feat_req else [],
                ),
                lobster_level(
                    "requirements",
                    "Feature Requirements",
                    feat_req_list,
                    trace_to = _cond_names((has_asr, "Assumed System Requirements")),
                    requires = feat_req_requires,
                ),
                lobster_level(
                    "requirements",
                    "Test Specifications",
                    test_spec_list,
                    trace_to = _cond_names((has_feat_req, "Feature Requirements")),
                ),
                lobster_level(
                    "requirements",
                    "Test Cases",
                    test_case_list,
                    trace_to = _cond_names((has_test_spec, "Test Specifications")),
                ),
                lobster_level(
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
                lobster_level(
                    "requirements",
                    "Forwarded AoUs",
                    forwarded_aou_markers_list,
                    trace_to = _cond_names((has_received_aou, "Received AoUs")),
                    # Release: emitted empty so received AoUs lacking a forward are reported.
                    emit_empty = strict and has_received_aou,
                ),
                lobster_level(
                    "requirements",
                    "Public API",
                    interface_req_list,
                    emit_empty = strict,
                ),
                lobster_level(
                    "requirements",
                    "Failure Modes",
                    fm_list,
                    trace_to = _cond_names((has_public_api, "Public API")),
                    emit_empty = strict,
                ),
                lobster_level(
                    "activity",
                    "Root Causes",
                    rc_list,
                    trace_to = _cond_names((has_fm, "Failure Modes")),
                    emit_empty = strict,
                ),
                lobster_level(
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
                lobster_level(
                    "activity",
                    "Unit Test",
                    unit_test_list,
                    trace_to = _cond_names((has_comp_req, "Component Requirements")),
                    emit_empty = strict,
                ),
                lobster_level(
                    "activity",
                    "Integration Test",
                    integration_test_list,
                    trace_to = _cond_names((has_comp_req, "Component Requirements")),
                ),
                lobster_level(
                    "activity",
                    "Manual Analysis",
                    manual_analysis_files,
                    trace_to = _cond_names((has_received_aou, "Received AoUs")),
                ),
                lobster_level(
                    "activity",
                    "Test Case Coverage",
                    coverage_list,
                    trace_to = _cond_names((has_comp_req, "Component Requirements")),
                    emit_empty = strict,
                ),
                lobster_level(
                    "implementation",
                    "Architecture",
                    comp_arch_list,
                    trace_to = _cond_names((has_comp_req, "Component Requirements")),
                    emit_empty = strict,
                ),
                lobster_level(
                    "requirements",
                    "Assumptions of Use",
                    own_aou_list,
                ),
                lobster_level(
                    "requirements",
                    "Root Cause Assessments",
                    assessment_list,
                    trace_to = _cond_names(
                        (has_rc, "Root Causes"),
                        (has_own_aou, "Assumptions of Use"),
                    ),
                    emit_empty = strict,
                ),
            ],
        )
        lobster_report_file = lobster.report
        lobster_html_report = lobster.html_report
        output_files.extend([lobster.config, lobster_report_file])
        if lobster_html_report:
            output_files.append(lobster_html_report)

        # RST pages live under the Sphinx srcdir, referenced by the index toctree.
        # With test sources the snapshot step publishes the directory, so the
        # generator output must not use that path.
        lobster_generated_dir = ctx.actions.declare_directory(
            "{}/{}{}".format(ctx.label.name, TRACEABILITY_DIR, "_generated" if test_source_list else ""),
        )
        rst_args = ctx.actions.args()
        rst_args.add(lobster_report_file.path)
        rst_args.add_all(["--out-dir", lobster_generated_dir.path])

        source_link_inputs = add_source_link_args(ctx, rst_args)
        ctx.actions.run(
            executable = ctx.executable._lobster_rst_report,
            inputs = [lobster_report_file] + source_link_inputs,
            outputs = [lobster_generated_dir],
            arguments = [rst_args],
            progress_message = "lobster-rst-report (pages) {}".format(ctx.label.name),
        )
        lobster_rst_dir = lobster_generated_dir
        if test_source_list:
            lobster_rst_dir = _snapshot_traceability_report(
                ctx,
                lobster_rst_dir,
                test_spec_list + test_case_list,
                test_source_list,
            )
        output_files.append(lobster_rst_dir)

    return struct(
        report = lobster_report_file,
        html_report = lobster_html_report,
        rst_dir = lobster_rst_dir,
        output_files = output_files,
    )
