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

    Each step has `tool`, `args`, optional `warn_message`, and optional
    `forward_args` to pass the test's arguments to the tool.

    Args:
        steps: Ordered tool steps to render.

    Returns:
        Executable shell script text.
    """
    lines = [
        "#!/usr/bin/env bash",
        "verdict_status=0",
        "run_step() { \"$@\" || verdict_status=1; }",
        "warn_step() { warning=$1; shift; \"$@\" || echo \"$warning\"; }",
    ]

    for step in steps:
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
    """Creates an executable test script and runfiles for verdict tool steps.

    A step's `tool` is an executable target. `inputs` are files needed by the
    script in addition to the tools and their runfiles. `executable_name`
    defaults to `<name>_verdict_test`.

    Args:
        ctx: Rule implementation context.
        steps: Ordered tool steps to run.
        inputs: Additional files required by the test.
        executable_name: Optional name for the generated test executable.

    Returns:
        Struct containing the test executable and its runfiles.
    """
    rendered_steps = []
    runfiles = ctx.runfiles(files = inputs)

    for step in steps:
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

def lobster_ci_test(ctx, report, maturity, executable_name):
    """Creates the lobster-ci-report test for `report`; passes trivially when `report` is None."""
    if report == None:
        return verdict_test(ctx, steps = [], inputs = [], executable_name = executable_name)
    return verdict_test(
        ctx,
        steps = [lobster_ci_step(ctx, report, maturity)],
        inputs = [report],
        executable_name = executable_name,
    )
