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

load(":test_specification_test.bzl", "test_specification_test_suite")

exports_files(["spec.rst"])

# TL2: analysis-contract tests (providers, action arguments, expected analysis failures).
test_specification_test_suite(name = "test_specification_analysis")
