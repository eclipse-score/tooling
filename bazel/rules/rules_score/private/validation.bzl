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

"""Shared helpers for running validation profiles from SCORE Bazel rules."""

load(":maturity.bzl", "tool_flag")
load(":verdict.bzl", "verdict_test")

PROFILES = struct(
    ARCHITECTURAL_DESIGN = "architectural-design",
    DEPENDABLE_ELEMENT = "dependable-element",
    UNIT = "unit",
)

VALIDATION_ATTRS = {
    "_validation_cli": attr.label(
        default = Label("//validation/core:validation_cli"),
        executable = True,
        cfg = "exec",
        doc = "Validation CLI executable.",
    ),
}

VALIDATION_TEST_ATTRS = {
    "_validation_cli": attr.label(
        default = Label("//validation/core:validation_cli"),
        executable = True,
        cfg = config.exec(exec_group = "test"),
        doc = "Validation CLI executable for test execution.",
    ),
}

def validation_step(ctx, *, profile, validation_inputs, maturity, log_level):
    """Returns the verdict step running the validation CLI; development maturity warns.

    Args:
        ctx: Rule implementation context with the `_validation_cli` attribute.
        profile: Validation profile name.
        validation_inputs: File with the runfiles-relative validation inputs.
        maturity: Maturity policy controlling validation error handling.
        log_level: Logging level passed to the validation CLI.

    Returns:
        Step for `verdict_test`.
    """
    return struct(
        tool = ctx.attr._validation_cli,
        args = [
            "--profile",
            profile,
            "--inputs",
            validation_inputs.short_path,
            "--log-level",
            log_level,
        ] + tool_flag(maturity, "--warn-on-errors"),
    )

def run_validation_test(
        ctx,
        *,
        profile,
        input_bundle,
        inputs,
        maturity,
        log_level,
        extra_steps = []):
    """Create a verdict test running the validation CLI with runfiles-relative inputs.

    Args:
        ctx: Rule implementation context.
        profile: Validation profile name.
        input_bundle: Structured validation input data.
        inputs: Files required by the validation action and test runfiles.
        maturity: Maturity policy controlling validation error handling.
        log_level: Logging level passed to the validation CLI.
        extra_steps: Verdict steps run after the validation CLI; `inputs` holds their files.

    Returns:
        Struct containing the test executable and runfiles.
    """

    validation_inputs = ctx.actions.declare_file(ctx.label.name + "/validation_inputs.json")
    ctx.actions.write(
        output = validation_inputs,
        content = json.encode_indent(input_bundle, indent = "  "),
    )

    return verdict_test(
        ctx,
        steps = [validation_step(
            ctx,
            profile = profile,
            validation_inputs = validation_inputs,
            maturity = maturity,
            log_level = log_level,
        )] + extra_steps,
        inputs = [validation_inputs] + inputs,
    )
