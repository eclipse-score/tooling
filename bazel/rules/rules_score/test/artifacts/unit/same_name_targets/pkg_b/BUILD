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

load("@score_tooling//bazel/rules/rules_score:rules_score.bzl", "component", "unit")

package(default_visibility = ["//artifacts/unit:__pkg__"])

# Deliberately named the same as the targets in //artifacts/unit/same_name_targets/pkg_a;
# only design_name tells them apart in the architecture diagram.
# See //artifacts/unit:same_name_components_lib.
unit(
    name = "dup_unit",
    testonly = True,
    design_name = "dup_unit_b",
    maturity = "development",
    tests = [],
    unit_design = [],
    implementation = ["//lib/tl3:mock_lib1"],
)

component(
    name = "dup_comp",
    testonly = True,
    components = [":dup_unit"],
    design_name = "dup_comp_b",
    requirements = [
        "//lib/tl3:comp_req",
        "//lib/tl3:feat_req",
    ],
    tags = ["manual"],
    tests = [],
)
