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

load("@rules_rust//rust:defs.bzl", "rust_library", "rust_test")

rust_library(
    name = "hierarchy_adapter",
    srcs = [
        "src/adapter.rs",
        "src/class.rs",
        "src/component.rs",
        "src/lib.rs",
        "src/model.rs",
    ],
    crate_root = "src/lib.rs",
    visibility = ["//visibility:public"],
    deps = [
        "//tools/metamodel/class:class_diagram",
        "//tools/metamodel/common:diagnostics",
        "//tools/metamodel/component:component_diagram",
        "@sysmlv2_sdk//:model",
        "@sysmlv2_sdk//:transform",
    ],
)

alias(
    name = "adapter",
    actual = "//sysmlv2:architecture_adapter",
    visibility = ["//visibility:public"],
)

rust_test(
    name = "hierarchy_adapter_test",
    srcs = [
        "tests/adapter_test.rs",
        "tests/class_test.rs",
        "tests/component_test.rs",
    ],
    crate_root = "tests/adapter_test.rs",
    deps = [
        ":hierarchy_adapter",
        "//tools/metamodel/class:class_diagram",
        "//tools/metamodel/common:diagnostics",
        "//tools/metamodel/component:component_diagram",
        "//tools/serialization/flatbuffers/component:component_serializer",
        "//validation/core:validation",
        "@crates_score_tooling//:serde_json",
    ],
)
