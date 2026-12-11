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

"""Helpers for building tests that run one or more verdict tools."""

load(":maturity.bzl", "is_development")

def _shell_quote(value):
    return "'" + str(value).replace("'", "'\"'\"'") + "'"

def render_verdict_script(steps):
    """Renders an executable script that runs every tool and fails on any error.

    Each step has either `tool`, `args`, optional `warn_message` and optional
    `forward_args` to pass the test's arguments to the tool, or `findings` (a
    findings file path, one finding per line) and `warn_only`. A non-empty
    findings file is printed and fails the script unless `warn_only`.

    Args:
        steps: Ordered steps to render.

    Returns:
        Executable shell script text.
    """
    lines = [
        "#!/usr/bin/env bash",
        "verdict_status=0",
        "run_step() { \"$@\" || verdict_status=1; }",
        "warn_step() { warning=$1; shift; \"$@\" || echo \"$warning\"; }",
    ]
    if any([getattr(step, "findings", None) for step in steps]):
        lines.append(
            "report_findings() { severity=$2; while IFS= read -r finding || [ -n \"$finding\" ]; do " +
            "echo \"$severity: $finding\"; [ \"$severity\" = WARNING ] || verdict_status=1; done < \"$1\"; }",
        )

    for step in steps:
        findings = getattr(step, "findings", None)
        if findings:
            lines.append("report_findings {} {}".format(
                _shell_quote(findings),
                "WARNING" if step.warn_only else "ERROR",
            ))
            continue
        command = [_shell_quote(step.tool)] + [_shell_quote(arg) for arg in step.args]
        if getattr(step, "forward_args", False):
            command.append('"$@"')
        warn_message = getattr(step, "warn_message", None)
        if warn_message:
            lines.append("warn_step " + _shell_quote(warn_message) + " " + " ".join(command))
        else:
            lines.append("run_step " + " ".join(command))

    lines.append('exit "$verdict_status"')
    return "\n".join(lines) + "\n"

def verdict_test(ctx, steps, inputs, executable_name = None):
    """Creates an executable test script and runfiles for verdict steps.

    A tool step's `tool` is an executable target. A findings step has a
    `findings` File and `warn_only`. `inputs` are files needed by the script
    in addition to the tools and their runfiles. `executable_name` defaults
    to `<name>_verdict_test`.

    Args:
        ctx: Rule implementation context.
        steps: Ordered steps to run.
        inputs: Additional files required by the test.
        executable_name: Optional name for the generated test executable.

    Returns:
        Struct containing the test executable and its runfiles.
    """
    rendered_steps = []
    runfiles = ctx.runfiles(files = inputs)

    for step in steps:
        findings = getattr(step, "findings", None)
        if findings:
            rendered_steps.append(struct(findings = findings.short_path, warn_only = step.warn_only))
            runfiles = runfiles.merge(ctx.runfiles(files = [findings]))
            continue

        tool = step.tool[DefaultInfo]
        executable = tool.files_to_run.executable
        if not executable:
            fail("Verdict step tool {} has no executable".format(step.tool.label))

        # A bare file name would be looked up on PATH.
        path = executable.short_path
        rendered_steps.append(struct(
            tool = path if "/" in path else "./" + path,
            args = step.args,
            forward_args = getattr(step, "forward_args", False),
            warn_message = getattr(step, "warn_message", None),
        ))
        runfiles = runfiles.merge(ctx.runfiles(files = [executable]))
        runfiles = runfiles.merge(tool.default_runfiles)

    executable = ctx.actions.declare_file(executable_name or ctx.label.name + "_verdict_test")
    ctx.actions.write(
        output = executable,
        content = render_verdict_script(rendered_steps),
        is_executable = True,
    )
    return struct(executable = executable, runfiles = runfiles)

def lobster_ci_step(ctx, report, maturity):
    """Returns the step running `_lobster_ci_report` on `report`; development only warns."""
    return struct(
        tool = ctx.attr._lobster_ci_report,
        args = [report.short_path],
        warn_message = "WARNING: lobster traceability check failed (maturity=development)" if is_development(maturity) else None,
    )

def lobster_ci_test(ctx, report, maturity, executable_name, findings = None):
    """Creates the lobster-ci-report test for `report`, plus an optional findings step.

    Args:
        ctx: Rule implementation context.
        report: The lobster report File to check, or None to skip the check.
        maturity: Maturity of the rule; development only warns.
        executable_name: Name of the generated test executable.
        findings: Optional findings File with one finding per line; reported as errors, or as
            warnings at development maturity.

    Returns:
        The result of `verdict_test`.
    """
    steps = []
    inputs = []
    if report != None:
        steps.append(lobster_ci_step(ctx, report, maturity))
        inputs.append(report)
    if findings != None:
        steps.append(struct(findings = findings, warn_only = is_development(maturity)))
    return verdict_test(ctx, steps = steps, inputs = inputs, executable_name = executable_name)
