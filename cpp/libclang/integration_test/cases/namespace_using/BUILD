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
load("//cpp/libclang/integration_test:test_rules.bzl", "cpp_parser_integration_test")

cc_library(
    name = "namespace_using",
    srcs = [
        "first.cpp",
        "second.cpp",
    ],
    hdrs = ["aliases.h"],
    visibility = ["//visibility:public"],
)

cpp_parser_integration_test(
    name = "test_namespace_using",
    expected_output = ["expected.json"],
    target = ":namespace_using",
)
