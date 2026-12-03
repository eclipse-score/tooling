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

load(":requirements_spn_test.bzl", "requirements_spn_test_suite")

filegroup(
    name = "docs",
    srcs = ["//lib:fixtures/needs.json"],
)

filegroup(
    name = "needs_json",
    srcs = ["//lib:fixtures/needs.json"],
)

# TL2: analysis-contract tests (providers, action arguments, expected analysis failures).
requirements_spn_test_suite(name = "requirements_spn_analysis")
