# *******************************************************************************
# Copyright (c) 2025 Contributors to the Eclipse Foundation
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

"""Define workspace targets for formatting and Starlark lint checks."""

load("@aspect_rules_lint//format:defs.bzl", "format_multirun", "format_test")
load("@buildifier_prebuilt//:rules.bzl", "buildifier", "buildifier_test")

# Maps a user-facing language name to the (attribute, formatter label) pair that
# is forwarded to aspect_rules_lint's format_multirun / format_test rules.
_FORMATTERS = {
    "python": ("python", "@aspect_rules_lint//format:ruff"),
    "rust": ("rust", "@score_tooling//third_party/format:rustfmt_with_policies"),
    "starlark": ("starlark", "@buildifier_prebuilt//:buildifier"),
    "yaml": ("yaml", "@aspect_rules_lint//format:yamlfmt"),
    "cpp": ("cc", "@llvm_toolchain//:clang-format"),
}

# Languages enabled when the caller does not specify a selection. C++ is left
# out so that projects without C++ code do not depend on the LLVM toolchain.
_DEFAULT_LANGUAGES = ["python", "rust", "starlark", "yaml"]

def use_format_targets(
        fix_name = "format.fix",
        check_name = "format.check",
        languages = None,
        starlark_lint_fix_name = "buildifier_lint.fix",
        starlark_lint_check_name = "buildifier_lint.check",
        starlark_lint_warnings = None):
    """Registers format and Starlark lint targets for the selected languages.

    When `starlark` is enabled, additionally registers buildifier lint targets
    (formatting alone does not report buildifier lint warnings).

    Args:
        fix_name: Name of the format_multirun target that applies formatting.
        check_name: Name of the format_test target that checks formatting.
        languages: List of language names to enable. Supported values are the
            keys of _FORMATTERS.
        starlark_lint_fix_name: Name of the buildifier target that applies
            lint fixes and formatting.
        starlark_lint_check_name: Name of the buildifier_test target that
            fails on lint warnings and unformatted files.
        starlark_lint_warnings: Buildifier warnings to enable or disable, each
            prefixed with `+` or `-` (e.g. `["-module-docstring"]`). Defaults to
            buildifier's default warning set.
    """
    if languages == None:
        languages = _DEFAULT_LANGUAGES

    formatters = {}
    for language in languages:
        if language not in _FORMATTERS:
            fail("Unsupported format language '{}'. Supported languages are: {}.".format(
                language,
                ", ".join(sorted(_FORMATTERS.keys())),
            ))
        attribute, label = _FORMATTERS[language]
        formatters[attribute] = label

    format_multirun(
        name = fix_name,
        visibility = ["//visibility:public"],
        tags = ["manual"],
        **formatters
    )

    format_test(
        name = check_name,
        no_sandbox = True,
        workspace = "//:MODULE.bazel",
        tags = ["manual"],
        visibility = ["//visibility:public"],
        **formatters
    )

    if "starlark" in languages:
        buildifier(
            name = starlark_lint_fix_name,
            lint_mode = "fix",
            lint_warnings = starlark_lint_warnings,
            mode = "fix",
            tags = ["manual"],
            visibility = ["//visibility:public"],
        )

        buildifier_test(
            name = starlark_lint_check_name,
            lint_mode = "warn",
            lint_warnings = starlark_lint_warnings,
            mode = "check",
            no_sandbox = True,
            workspace = "//:MODULE.bazel",
            tags = ["manual"],
            visibility = ["//visibility:public"],
        )
