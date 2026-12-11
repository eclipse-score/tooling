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

load(":unit_test.bzl", "unit_test_suite")

exports_files([
    "fixture_lib.cc",
    "fixture_lib.h",
    "fixture_test.cc",
    "fixture_textual.inc",
])

# TL2: analysis-contract tests (providers, action arguments, expected analysis failures).
unit_test_suite(name = "unit_analysis")
