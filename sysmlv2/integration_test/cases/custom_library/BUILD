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

load("//sysmlv2:tool.bzl", "sysmlv2_library")
load("//sysmlv2/integration_test:test_rules.bzl", "sysmlv2_integration_test")

sysmlv2_library(
    name = "sensor_library",
    srcs = ["vocabulary.sysml"],
)

sysmlv2_library(
    name = "actuator_library",
    srcs = ["actuator_vocabulary.sysml"],
)

sysmlv2_library(
    name = "custom_library",
    srcs = [
        ":actuator_library",
        ":sensor_library",
    ],
)

sysmlv2_integration_test(
    name = "test_custom_library",
    expected = "expected.json",
    library = ":custom_library",
    model = "model.sysml",
)
