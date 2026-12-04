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

load("@rules_shell//shell:sh_test.bzl", "sh_test")
load(
    "@score_tooling//bazel/rules/rules_score:rules_score.bzl",
    "assumed_system_requirements",
    "component",
    "component_requirements",
    "unit",
)
load("//lib:artifacts.bzl", "component_architecture_lobster", "golden_test", "output_file")

# TL3: architecture lobster of a component with two component requirements.
assumed_system_requirements(
    name = "asr",
    srcs = ["//lib:fixtures/asr.trlc"],
)

component_requirements(
    name = "comp_req",
    srcs = ["comp_req.trlc"],
    deps = [":asr"],
)

component(
    name = "comp",
    components = [],
    requirements = [":comp_req"],
    tags = ["manual"],
    tests = [],
)

component_architecture_lobster(
    name = "comp_architecture_lobster",
    src = ":comp",
)

# Refresh with: bazel run //artifacts/component:architecture_lobster_golden
golden_test(
    name = "architecture_lobster_golden",
    src = ":comp_architecture_lobster",
    golden = "comp_architecture.lobster.golden",
)

# A test target shared by unit_a (in parent) and unit_b (in child).
unit(
    name = "shared_unit_a",
    testonly = True,
    maturity = "development",
    tests = ["//lib/tl3:test_unit_tests"],
    unit_design = ["//lib/tl3:test_unit_design"],
    implementation = ["//lib/tl3:mock_lib1"],
)

unit(
    name = "shared_unit_b",
    testonly = True,
    maturity = "development",
    tests = ["//lib/tl3:test_unit_tests"],
    unit_design = ["//lib/tl3:test_unit_design"],
    implementation = ["//lib/tl3:mock_lib1"],
)

component(
    name = "shared_child",
    testonly = True,
    components = [":shared_unit_b"],
    requirements = ["//lib/tl3:comp_req"],
    tags = ["manual"],
    tests = [],
)

component(
    name = "shared_parent",
    testonly = True,
    components = [
        ":shared_unit_a",
        ":shared_child",
    ],
    requirements = ["//lib/tl3:comp_req"],
    tags = ["manual"],
    tests = [],
)

output_file(
    name = "shared_parent_report",
    src = ":shared_parent",
    suffix = "shared_parent_report.json",
)

sh_test(
    name = "shared_test_target_reported_once_test",
    srcs = ["check_unit_test_items.sh"],
    args = [
        "$(rootpath :shared_parent_report)",
        "2",
    ],
    data = [":shared_parent_report"],
)

# Component tests are traced as the "Integration Test" level, accepted by lobster.
component(
    name = "tests_comp",
    testonly = True,
    maturity = "development",
    requirements = ["//lib/tl3:comp_req"],
    tags = ["manual"],
    tests = ["//lib/tl3:test_unit_tests"],
)

output_file(
    name = "tests_comp_report",
    src = ":tests_comp",
    suffix = "tests_comp_report.json",
)

sh_test(
    name = "component_tests_traced_test",
    srcs = ["check_unit_test_items.sh"],
    args = [
        "$(rootpath :tests_comp_report)",
        "2",
        "'Integration Test'",
    ],
    data = [":tests_comp_report"],
)
