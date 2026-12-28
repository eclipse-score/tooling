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

load("//sysmlv2:tool.bzl", "sysmlv2_architecture")
load("//sysmlv2/integration_test:test_rules.bzl", "sysmlv2_adapter_test")

filegroup(
    name = "architecture_definitions",
    srcs = ["definitions.sysml"],
)

filegroup(
    name = "architecture_sources",
    srcs = [
        "root.sysml",
        ":architecture_definitions",
    ],
)

sysmlv2_architecture(
    name = "filegroup_architecture",
    component_design = [":architecture_sources"],
    library = "//sysmlv2:score_architecture_library",
)

sysmlv2_adapter_test(
    name = "test_architecture_filegroup",
    architecture = ":filegroup_architecture",
    expected = "expected.json",
    view = "component",
)
