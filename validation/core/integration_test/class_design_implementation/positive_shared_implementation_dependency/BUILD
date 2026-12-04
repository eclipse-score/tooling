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
load("//bazel/rules/rules_score:rules_score.bzl", "unit", "unit_design")
load("//validation/core/integration_test:puml_fixture.bzl", "provider_fbs_fixture_bundle")

unit_design(
    name = "unit_design",
    static = ["class_diagram.puml"],
    visibility = ["//visibility:private"],
)

cc_library(
    name = "shared_types",
    hdrs = ["shared.h"],
)

cc_library(
    name = "implementation_one",
    srcs = ["implementation_one.cpp"],
    deps = [":shared_types"],
)

cc_library(
    name = "implementation_two",
    srcs = ["implementation_two.cpp"],
    deps = [":shared_types"],
)

unit(
    name = "unit",
    testonly = False,
    maturity = "development",
    tests = [],
    unit_design = [":unit_design"],
    visibility = ["//visibility:private"],
    implementation = [
        ":implementation_one",
        ":implementation_two",
    ],
)

provider_fbs_fixture_bundle(
    name = "fbs",
    visibility = ["//visibility:private"],
    deps = [
        ":unit",
        ":unit_design",
    ],
)

filegroup(
    name = "case_data",
    srcs = [
        "expected.yaml",
        ":fbs",
    ],
    visibility = ["//validation/core/integration_test:__subpackages__"],
)
