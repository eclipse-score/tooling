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

load("@rules_cc//cc:cc_library.bzl", "cc_library")
load("@rules_cc//cc:cc_test.bzl", "cc_test")
load(
    "@score_tooling//bazel/rules/rules_score:rules_score.bzl",
    "architectural_design",
    "assumed_system_requirements",
    "component",
    "component_requirements",
    "dependability_analysis",
    "dependable_element",
    "failure_modes",
    "fault_trees",
    "feature_requirements",
    "safety_analysis",
    "unit",
    "unit_design",
)

exports_files(["MODULE.bazel"])

# Exposes source files to the parent workspace so that the rules_score_doc
# Sphinx build can reference them via sphinx_docs_library without copies.
filegroup(
    name = "doc_sources",
    srcs = [
        "BUILD",
        "MODULE.bazel",
        "docs/class_design.puml",
        "docs/public_api.puml",
        "docs/static_design.puml",
        "requirements/asr.trlc",
        "requirements/component_requirements.trlc",
        "requirements/feature_requirements.trlc",
        "safety_analysis/assessments.trlc",
        "safety_analysis/failure_modes.trlc",
        "safety_analysis/fta_wrong_value_returned.puml",
        "src/my_unit.cpp",
        "src/my_unit.h",
        "src/my_unit_test.cpp",
        "test_case_coverage.lock.yaml",
    ],
    visibility = ["//bazel/rules/rules_score:__pkg__"],
)

# tutorial: requirements
assumed_system_requirements(
    name = "assumed_system_requirements",
    srcs = ["requirements/asr.trlc"],
    visibility = ["//visibility:public"],
)

feature_requirements(
    name = "feature_requirements",
    srcs = ["requirements/feature_requirements.trlc"],
    visibility = ["//visibility:public"],
    deps = [":assumed_system_requirements"],
)

component_requirements(
    name = "component_requirements",
    srcs = ["requirements/component_requirements.trlc"],
    visibility = ["//visibility:public"],
    deps = [":feature_requirements"],
)

# tutorial: architecture
architectural_design(
    name = "my_arch",
    package = "my_arch_api",
    public_api = ["docs/public_api.puml"],
    static = ["docs/static_design.puml"],
)

# tutorial: libraries
cc_library(
    name = "my_unit_hdr",
    srcs = [],
    hdrs = ["src/my_unit.h"],
)

cc_library(
    name = "my_unit_lib",
    srcs = ["src/my_unit.cpp"],
    deps = [":my_unit_hdr"],
)

# tutorial: test
cc_test(
    name = "my_unit_test",
    srcs = ["src/my_unit_test.cpp"],
    deps = [
        ":my_unit_lib",
        "@googletest//:gtest_main",
    ],
)

# tutorial: unit
unit_design(
    name = "MyUnit_design",
    static = ["docs/class_design.puml"],
)

unit(
    name = "MyUnit",
    scope = [":my_unit_hdr"],
    tests = [":my_unit_test"],
    unit_design = [":MyUnit_design"],
    implementation = [":my_unit_lib"],
)

# tutorial: component
component(
    name = "MyComponent",
    components = [":MyUnit"],
    requirements = [
        ":component_requirements",
        ":feature_requirements",
    ],
    test_case_coverage_lock = "test_case_coverage.lock.yaml",
)

# tutorial: safety
failure_modes(
    name = "my_failure_modes",
    srcs = ["safety_analysis/failure_modes.trlc"],
    deps = [":my_arch"],
)

fault_trees(
    name = "my_fault_trees",
    srcs = ["safety_analysis/fta_wrong_value_returned.puml"],
    fta_package = "minimal_fta",
    deps = [":my_failure_modes"],
)

safety_analysis(
    name = "my_safety_analysis",
    assessments = ["safety_analysis/assessments.trlc"],
    failure_modes = [":my_failure_modes"],
    fault_trees = ":my_fault_trees",
    safety_measures = [":component_requirements"],
)

dependability_analysis(
    name = "my_dependability_analysis",
    arch_design = ":my_arch",
    safety_analysis = [":my_safety_analysis"],
)

# tutorial: element
dependable_element(
    name = "my_element",
    architectural_design = [":my_arch"],
    components = [":MyComponent"],
    dependability_analysis = [":my_dependability_analysis"],
    integrity_level = "B",
    requirements = [":feature_requirements"],
    tests = [],
)
# tutorial: end
