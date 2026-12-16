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

load("@pip_rules_score//:requirements.bzl", rules_score_requirement = "requirement")
load("@rules_python//python:defs.bzl", "py_binary", "py_library", "py_test")
load(":source_links.bzl", "stamp_setting")

# For the API docs of rules_score.
exports_files(
    ["source_links.bzl"],
    visibility = ["//bazel/rules/rules_score:__pkg__"],
)

config_setting(
    name = "stamp_enabled",
    values = {"stamp": "true"},
)

stamp_setting(
    name = "stamped",
    enabled = select({
        ":stamp_enabled": True,
        "//conditions:default": False,
    }),
    visibility = ["//visibility:public"],
)

py_library(
    name = "gtest_instances",
    srcs = [
        "__init__.py",
        "gtest_instances.py",
    ],
    imports = [".."],
    visibility = ["//bazel/rules/rules_score:__subpackages__"],
)

py_library(
    name = "lobster_rst_report_lib",
    srcs = [
        "_helpers.py",
        "_renderers.py",
        "rst_report.py",
    ],
    imports = [".."],
    visibility = ["//bazel/rules/rules_score/src/test_case_coverage:__pkg__"],
    deps = [
        ":gtest_instances",
        "@lobster//lobster/common",
        rules_score_requirement("docutils"),
    ],
)

py_binary(
    name = "lobster-rst-report",
    srcs = ["lobster-rst-report.py"],
    visibility = ["//visibility:public"],
    deps = [":lobster_rst_report_lib"],
)

py_test(
    name = "test_rst_report",
    size = "small",
    srcs = ["test_rst_report.py"],
    deps = [
        ":lobster_rst_report_lib",
        "@lobster//lobster/common",
        rules_score_requirement("docutils"),
        rules_score_requirement("sphinx"),
        rules_score_requirement("sphinx_design"),
    ],
)

py_test(
    name = "test_gtest_instances",
    size = "small",
    srcs = ["test_gtest_instances.py"],
    deps = [":gtest_instances"],
)
