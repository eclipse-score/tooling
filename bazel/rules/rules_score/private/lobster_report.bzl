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
    """Converts gtest XML reports to one gtest.lobster file."""
    lobster_file, _ = subrule_lobster_gtest(xml_files)
    return lobster_file

def build_lobster_report(ctx, config_name, levels, html = True):
    """Writes the tracing policy of `levels` and runs the report subrules.

    Args:
        ctx: Rule context.
        config_name: Output path of the config, relative to the package. LOBSTER
            reads it as YAML only with a .yaml extension.
        levels: lobster_level() results in report order; None entries are skipped.
            The report reads the Files of the levels.
        html: Whether to also build the HTML report.

    Returns:
        Struct with config, report and html_report (None without `html`).
    """
    config = ctx.actions.declare_file(config_name)

    # JSON is valid YAML.
    levels = [level for level in levels if level]
    policy = {"levels": [level.policy for level in levels]}
    ctx.actions.write(config, json.encode_indent(policy, indent = "  ") + "\n")
    report = subrule_lobster_report([f for level in levels for f in level.files], config)
    return struct(
        config = config,
        report = report,
        html_report = subrule_lobster_html_report(report) if html else None,
    )
