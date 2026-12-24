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

load("//sysmlv2/integration_test:test_rules.bzl", "sysmlv2_integration_test")

sysmlv2_integration_test(
    name = "test_architecture_hierarchy",
    expected = "expected.json",
    expected_architecture = "expected_architecture.json",
    library = "//sysmlv2:architecture_test_library",
    model = "model.sysml",
)
