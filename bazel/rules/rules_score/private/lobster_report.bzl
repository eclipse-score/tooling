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

"""Builds Lobster gtest items and traceability reports.

Calling rules must list the used subrules in their `subrules`; rules using
both helpers can use LOBSTER_REPORT_SUBRULES.
"""

load("@lobster//:lobster.bzl", "subrule_lobster_gtest", "subrule_lobster_html_report", "subrule_lobster_report")
load("@lobster_capabilities//:capabilities.bzl", "SUPPORTS_DERIVE_GWT_FROM_TEST_NAME")
load("//bazel/rules/rules_score/private:lobster_config.bzl", "format_lobster_sources")

LOBSTER_REPORT_SUBRULES = [subrule_lobster_gtest, subrule_lobster_report, subrule_lobster_html_report]

# Rules using lobster_ci_test() need this attribute.
LOBSTER_CI_ATTR = {
    "_lobster_ci_report": attr.label(
        default = Label("@lobster//:lobster-ci-report"),
        executable = True,
        cfg = config.exec(exec_group = "test"),
        doc = "lobster-ci-report executable used to validate traceability at test time.",
    ),
}

def build_gtest_lobster(xml_files):
    """Converts gtest XML reports to one gtest.lobster file.

    Given/When/Then is derived from conventionally named test cases where the
    lobster version supports it; older versions rely on record properties alone.
    """
    derive_gwt = {"derive_gwt_from_test_name": True} if SUPPORTS_DERIVE_GWT_FROM_TEST_NAME else {}
    lobster_file, _ = subrule_lobster_gtest(xml_files, **derive_gwt)
    return lobster_file

def build_lobster_report(
        ctx,
        config_name,
        template,
        sources = {},
        substitutions = {},
        inputs = [],
        html = True,
        report_output = None,
        report_tool = None):
    """Expands `template` into the Lobster config and runs the report subrules.

    The report inputs are the files of all `sources` plus `inputs`.

    Args:
        ctx: Rule context.
        config_name: Output path of the config, relative to the package.
        template: Config template File.
        sources: Dict of template placeholder to the Lobster files of that level.
        substitutions: Further, already rendered template substitutions.
        inputs: Further report input files not listed in `sources`.
        html: Whether to also build the HTML report.
        report_output: Optional package-relative output path for the report JSON.
        report_tool: FilesToRunProvider of the report executable, required when `report_output` is set.

    Returns:
        Struct with config, report and html_report (None without `html`).
    """
    config = ctx.actions.declare_file(config_name)
    ctx.actions.expand_template(
        template = template,
        output = config,
        substitutions = dict(
            {placeholder: format_lobster_sources(files) for placeholder, files in sources.items()},
            **substitutions
        ),
    )
    report_inputs = [f for files in sources.values() for f in files] + list(inputs)
    if report_output:
        if not report_tool:
            fail("report_tool is required when report_output is set")
        report = ctx.actions.declare_file(report_output)
        report_args = ctx.actions.args()
        report_args.add_all(["--lobster-config", config.path])
        report_args.add_all(["--out", report.path])
        ctx.actions.run(
            executable = report_tool,
            inputs = depset(report_inputs + [config]),
            outputs = [report],
            arguments = [report_args],
            mnemonic = "LobsterScopedReport",
            progress_message = "lobster-report {}".format(report.path),
        )
    else:
        report = subrule_lobster_report(report_inputs, config)
    return struct(
        config = config,
        report = report,
        html_report = subrule_lobster_html_report(report) if html else None,
    )
