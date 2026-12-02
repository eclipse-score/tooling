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

load("@rules_cc//cc:defs.bzl", "cc_library", "cc_test")
load(
    "@score_tooling//bazel/rules/rules_score:rules_score.bzl",
    "architectural_design",
    "assumed_system_requirements",
    "component_requirements",
    "dependability_analysis",
    "fault_trees",
    "feature_requirements",
    "safety_analysis",
    "unit_design",
)

# Buildable inputs shared by the TL3 artifact fixtures (the `//lib` helpers of TL2 are
# analysis-only). Chain: asr_trlc <- feat_req <- comp_req, traced by `test_unit_tests`.

package(default_visibility = ["//visibility:public"])

assumed_system_requirements(
    name = "asr_trlc",
    srcs = ["assumed_system_requirements.trlc"],
)

feature_requirements(
    name = "feat_req",
    srcs = ["feature_requirements.trlc"],
    deps = [":asr_trlc"],
)

component_requirements(
    name = "comp_req",
    srcs = ["component_requirements.trlc"],
    deps = [
        ":asr_trlc",
        ":feat_req",
    ],
)

cc_library(
    name = "mock_lib1",
    srcs = ["mock_lib1.cc"],
)

cc_library(
    name = "mock_lib2",
    srcs = ["mock_lib2.cc"],
)

cc_test(
    name = "test_unit_tests",
    testonly = True,
    srcs = ["test_unit_test.cc"],
    tags = ["manual"],
    deps = [
        ":mock_lib1",
        ":mock_lib2",
        "@googletest//:gtest_main",
    ],
)

unit_design(
    name = "test_unit_design",
    dynamic = ["dynamic_architecture.rst"],
    static = ["static_architecture.rst"],
)

architectural_design(
    name = "arch_design",
    dynamic = ["dynamic_architecture.rst"],
    static = [
        "seooc_test_lib.puml",
        "static_architecture.rst",
    ],
)

fault_trees(name = "samplelibrary_fault_trees")

safety_analysis(
    name = "samplelibrary_safety_analysis",
    fault_trees = ":samplelibrary_fault_trees",
)

dependability_analysis(
    name = "dependability_analysis_target",
    arch_design = ":arch_design",
    dfa = ["dfa.rst"],
    safety_analysis = [":samplelibrary_safety_analysis"],
    tags = ["manual"],
)
