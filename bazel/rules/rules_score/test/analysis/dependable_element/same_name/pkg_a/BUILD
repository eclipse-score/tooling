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

load("@score_tooling//bazel/rules/rules_score:rules_score.bzl", "component", "glossary", "unit")

# Same-named targets in two packages, for the dependable_element staging tests.
package(default_visibility = ["//analysis/dependable_element:__pkg__"])

glossary(
    name = "dup",
    srcs = ["content.rst"],
    tags = ["manual"],
)

unit(
    name = "dup_unit",
    design_name = "dup_unit_a",
    tags = ["manual"],
    tests = [],
    unit_design = [],
    implementation = [],
)

component(
    name = "dup_comp",
    components = [":dup_unit"],
    design_name = "dup_comp_a",
    requirements = [],
    tags = ["manual"],
    tests = [],
)
