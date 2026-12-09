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

"""TL1 tests of the verdict script renderer."""

load("@bazel_skylib//lib:unittest.bzl", "loadingtest")
load("//bazel/rules/rules_score/private:verdict.bzl", "render_verdict_script")

def _safe_for_loadingtest(value):
    return value.replace("$", "<DOLLAR>").replace("\"", "<DQUOTE>").replace("'", "<QUOTE>")

_PREAMBLE = (
    "#!/usr/bin/env bash\n" +
    "verdict_status=0\n" +
    "run_step() { \"$@\" || verdict_status=1; }\n" +
    "warn_step() { warning=$1; shift; \"$@\" || echo \"$warning\"; }\n"
)

def verdict_test_suite(name):
    """Defines loading-phase tests for verdict script generation.

    Args:
        name: Prefix for generated test names.
    """
    env = loadingtest.make(name)
    loadingtest.equals(
        env,
        "renders_all_steps_and_accumulates_failures",
        _safe_for_loadingtest(_PREAMBLE +
                              "run_step 'tools/first' '--warn-on-errors'\n" +
                              "run_step 'tools/second' '--input' 'a file'\n" +
                              "exit \"$verdict_status\"\n"),
        _safe_for_loadingtest(render_verdict_script([
            struct(tool = "tools/first", args = ["--warn-on-errors"]),
            struct(tool = "tools/second", args = ["--input", "a file"]),
        ])),
    )

    loadingtest.equals(
        env,
        "renders_warn_only_step",
        _safe_for_loadingtest(_PREAMBLE +
                              "warn_step 'it'\"'\"'s failed' 'tools/ci' 'report.json'\n" +
                              "exit \"$verdict_status\"\n"),
        _safe_for_loadingtest(render_verdict_script([
            struct(tool = "tools/ci", args = ["report.json"], warn_message = "it's failed"),
        ])),
    )

    loadingtest.equals(
        env,
        "forwards_test_args_to_selected_step",
        _safe_for_loadingtest(_PREAMBLE +
                              "run_step 'tools/trlc' '--verify' \"$@\"\n" +
                              "exit \"$verdict_status\"\n"),
        _safe_for_loadingtest(render_verdict_script([
            struct(tool = "tools/trlc", args = ["--verify"], forward_args = True),
        ])),
    )

    loadingtest.equals(
        env,
        "renders_empty_step_list",
        _safe_for_loadingtest(_PREAMBLE + "exit \"$verdict_status\"\n"),
        _safe_for_loadingtest(render_verdict_script([])),
    )

    findings_function = (
        "report_findings() { severity=$2; while IFS= read -r finding || [ -n \"$finding\" ]; do " +
        "echo \"$severity: $finding\"; [ \"$severity\" = WARNING ] || verdict_status=1; done < \"$1\"; }\n"
    )
    loadingtest.equals(
        env,
        "renders_findings_steps",
        _safe_for_loadingtest(_PREAMBLE + findings_function +
                              "report_findings 'pkg/de/structural_findings.txt' ERROR\n" +
                              "report_findings 'pkg/de/other.txt' WARNING\n" +
                              "exit \"$verdict_status\"\n"),
        _safe_for_loadingtest(render_verdict_script([
            struct(findings = "pkg/de/structural_findings.txt", warn_only = False),
            struct(findings = "pkg/de/other.txt", warn_only = True),
        ])),
    )
