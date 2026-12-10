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

load(
    "@score_tooling//bazel/rules/rules_score:rules_score.bzl",
    "unit",
    "unit_design",
)

# The same cc_library validated against the same design, once from the main
# repository and once from a dependency module (sources under external/).

unit_design(
    name = "widget_design",
    static = ["widget_design.puml"],
)

unit(
    name = "widget_unit_main_repo",
    tests = [],
    unit_design = [":widget_design"],
    implementation = ["//fixtures/external_repo_unit:widget"],
)

unit(
    name = "widget_unit_external_repo",
    tests = [],
    unit_design = [":widget_design"],
    implementation = ["@external_repo_unit//:widget"],
)
