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

load("@bazel_skylib//rules:common_settings.bzl", "bool_flag")
load("@rules_cc//cc:cc_library.bzl", "cc_library")
load(
    "@score_tooling//bazel/rules/rules_score:rules_score.bzl",
    "architectural_design",
    "assumptions_of_use",
    "component",
    "dependability_analysis",
    "dependable_element",
    "failure_modes",
    "fault_trees",
    "safety_analysis",
    "unit",
)

exports_files(["MODULE.bazel"])

filegroup(
    name = "input_pointer_review_sources",
    srcs = [
        "aous.trlc",
        "public_api.puml",
    ],
    visibility = ["//visibility:public"],
)

filegroup(
    name = "other_library_aou_sources",
    testonly = True,
    srcs = [":other_library_aous"],
    visibility = ["//visibility:public"],
)

architectural_design(
    name = "sample_seooc_design",
    package = "other_library_api",
    public_api = [
        "public_api.puml",
    ],
    static = [
        "static_design.puml",
    ],
)

assumptions_of_use(
    name = "other_library_aous",
    srcs = ["aous.trlc"],
    visibility = ["//visibility:public"],
)

failure_modes(
    name = "other_library_failure_modes",
    srcs = ["failure_modes.trlc"],
    deps = [":sample_seooc_design"],
)

fault_trees(
    name = "other_library_fault_trees",
    srcs = ["fta.puml"],
    fta_package = "other_library_fta",
    deps = [":other_library_failure_modes"],
)

safety_analysis(
    name = "other_library_safety_analysis",
    assessments = ["assessments.trlc"],
    failure_modes = [":other_library_failure_modes"],
    fault_trees = ":other_library_fault_trees",
    safety_measures = [":other_library_aous"],
)

dependability_analysis(
    name = "other_library_dependability_analysis",
    arch_design = ":sample_seooc_design",
    safety_analysis = [":other_library_safety_analysis"],
)

# Selects the implementation variant; consumers pass --@some_other_library//:use_variant_2=true.
bool_flag(
    name = "use_variant_2",
    build_setting_default = False,
)

config_setting(
    name = "is_variant_2",
    flag_values = {":use_variant_2": "True"},
)

_VARIANT = select({
    ":is_variant_2": ["//variants/variant_2:variant"],
    "//conditions:default": ["//variants/variant_1:variant"],
})

unit(
    name = "abc",
    scope = ["//:__pkg__"],
    tests = [],
    unit_design = [],
    implementation = [
        ":some_other_library",
    ] + _VARIANT,
)

component(
    name = "component_example",
    components = [
        ":abc",
    ],
    requirements = [],  # TODO: define own requirements (removed circular dep on @seooc)
    tags = ["manual"],
    tests = [],
)

dependable_element(
    name = "other_seooc",
    architectural_design = [":sample_seooc_design"],
    components = [":component_example"],
    dependability_analysis = [":other_library_dependability_analysis"],
    integrity_level = "D",
    requirements = [],
    tests = [],
    visibility = ["//visibility:public"],
)

cc_library(
    name = "some_other_library",
    srcs = [],
    hdrs = ["other_library.h"],
    visibility = ["//visibility:public"],
    deps = _VARIANT,
)
