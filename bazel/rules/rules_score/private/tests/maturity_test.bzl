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

"""TL1 tests of the maturity helpers in maturity.bzl."""

load("@bazel_skylib//lib:unittest.bzl", "loadingtest")
load("//bazel/rules/rules_score/private:maturity.bzl", "is_development", "report_violations", "tool_flag")

def maturity_test_suite(name):
    """Defines loading-phase tests for the maturity helpers.

    Args:
        name: Prefix for generated test names.
    """
    env = loadingtest.make(name)

    for maturity, expected in [("development", True), ("release", False)]:
        loadingtest.equals(env, "is_development_" + maturity, expected, is_development(maturity))

    loadingtest.equals(env, "tool_flag_release", [], tool_flag("release", "--warn-on-errors"))
    loadingtest.equals(env, "tool_flag_development", ["--warn-on-errors"], tool_flag("development", "--warn-on-errors"))

    # A release violation fails the loading phase and a development one prints a warning; only the empty case is silent.
    loadingtest.equals(env, "report_violations_none_release", None, report_violations("release", []))
    loadingtest.equals(env, "report_violations_none_development", None, report_violations("development", []))
