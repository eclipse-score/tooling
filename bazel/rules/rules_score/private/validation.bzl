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

load(":maturity.bzl", "is_development")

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

def run_validation_test(
        ctx,
        *,
        profile,
        input_bundle,
        inputs,
        maturity,
        log_level):
    """Create a direct-executable validation test with runfiles-relative inputs.

    Args:
        ctx: Rule implementation context.
        profile: Validation profile name.
        input_bundle: Structured validation input data.
        inputs: Files required by the validation action and test runfiles.
        maturity: Maturity policy controlling validation error handling.
        log_level: Logging level passed to the validation CLI.

    Returns:
        Struct containing the test executable, runfiles, and environment.
    """

    validation_inputs = ctx.actions.declare_file(ctx.label.name + "/validation_inputs.json")
    ctx.actions.write(
        output = validation_inputs,
        content = json.encode_indent(input_bundle, indent = "  "),
    )

    executable = ctx.actions.declare_file(ctx.label.name + "_validation_test")
    ctx.actions.symlink(
        output = executable,
        target_file = ctx.executable._validation_cli,
        is_executable = True,
    )

    runfiles = ctx.runfiles(files = [validation_inputs] + inputs)
    runfiles = runfiles.merge(ctx.attr._validation_cli[DefaultInfo].default_runfiles)

    environment = {
        "SCORE_VALIDATION_PROFILE": profile,
        "SCORE_VALIDATION_INPUTS": validation_inputs.short_path,
        "SCORE_VALIDATION_LOG_LEVEL": log_level,
    }
    if is_development(maturity):
        environment["SCORE_VALIDATION_WARN_ON_ERRORS"] = "true"

    return struct(
        executable = executable,
        runfiles = runfiles,
        environment = environment,
    )
