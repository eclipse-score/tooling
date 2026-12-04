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
load("//cr_checker:cr_checker.bzl", "copyright_checker")
load("//third_party/format:macros.bzl", "use_format_targets")

package(default_visibility = ["//visibility:public"])

exports_files([
    ".bazelversion",
    "pyproject.toml",
])

copyright_checker(
    name = "copyright",
    # Whole-repo scope via a git exclude-magic pathspec: every file tracked
    # by git is checked except .github/skills (those SKILL.md / README.md
    # files are distributed verbatim to downstream repos via //:sync_skills
    # and are not subject to this repo's copyright checker).
    srcs = [
        ":(exclude).github/skills/**",
    ],
    config = "//cr_checker/resources:config",
    exclusion = "//cr_checker/resources:exclusion",
    template = "//cr_checker/resources:templates",
    visibility = ["//visibility:public"],
)

# Warnings below need manual changes (docstrings, unused variables, debug
# prints, naming) and are not yet fixed; everything else is enforced.
use_format_targets(
    starlark_lint_warnings = [
        "-bzl-visibility",
        "-dict-method-named-arg",
        "-function-docstring",
        "-function-docstring-args",
        "-function-docstring-header",
        "-function-docstring-return",
        "-module-docstring",
        "-name-conventions",
        "-no-effect",
        "-overly-nested-depset",
        "-print",
        "-unnamed-macro",
        "-unused-variable",
    ],
)
