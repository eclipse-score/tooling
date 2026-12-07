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

load(":maturity.bzl", "is_development", "tool_flag")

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

def _validation_log_name(ctx, profile):
    profile_name = profile.replace("-", "_")
    package_name = ctx.label.package.replace("/", "_")
    if package_name:
        return "{}.{}.{}.log".format(profile_name, package_name, ctx.label.name)
    return "{}.{}.log".format(profile_name, ctx.label.name)

def run_validation(
        ctx,
        *,
        validation_cli,
        profile,
        input_bundle,
        inputs,
        mnemonic,
        maturity,
        log_level):
    """Run the validation CLI for a profile-owned input bundle.

    Args:
        ctx: Rule context.
        validation_cli: Validation CLI executable File.
        profile: Validation CLI profile name.
        input_bundle: Dictionary serialized to validation_inputs.json.
        inputs: Input File objects required by the validation action.
        mnemonic: Action mnemonic for the validation action.
        maturity: Validation maturity policy. Development emits warnings and continues.
        log_level: Validation CLI log level.

    Returns:
        Struct with file and name fields describing the validation log entry.
    """

    validation_inputs = ctx.actions.declare_file(ctx.label.name + "/validation_inputs.json")
    validation_log = ctx.actions.declare_file(ctx.label.name + "/validation.log")

    ctx.actions.write(
        output = validation_inputs,
        content = json.encode_indent(input_bundle, indent = "  "),
    )

    validation_args = ctx.actions.args()
    validation_args.add("--profile", profile)
    validation_args.add("--inputs", validation_inputs)
    validation_args.add("--output", validation_log)
    validation_args.add("--log-level", log_level)
    validation_args.add_all(tool_flag(maturity, "--warn-on-errors"))

    ctx.actions.run(
        inputs = [validation_inputs] + inputs,
        outputs = [validation_log],
        executable = validation_cli,
        arguments = [validation_args],
        progress_message = "Running {} validation: {}".format(profile, ctx.label.name),
        mnemonic = mnemonic,
    )

    return struct(
        file = validation_log,
        name = _validation_log_name(ctx, profile),
    )

def run_validation_test(
        ctx,
        *,
        profile,
        input_bundle,
        inputs,
        maturity,
        log_level):
    """Create a direct-executable validation test with runfiles-relative inputs."""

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
