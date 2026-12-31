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

load("@rules_rust//rust:defs.bzl", "rust_binary", "rust_test")
load(":tool.bzl", "sysmlv2_library")

package(default_visibility = ["//visibility:public"])

exports_files([
    "README.md",
    "score_architecture.sysml",
    "sdk.BUILD",
    "sysmlv2.lock.json",
])

rust_binary(
    name = "architecture_adapter",
    srcs = ["main.rs"],
    deps = [
        "//sysmlv2/adapter:hierarchy_adapter",
        "//tools/metamodel/common:diagnostics",
        "//tools/metamodel/common:diagnostics_cli",
        "//tools/serialization/flatbuffers/class:class_serializer",
        "//tools/serialization/flatbuffers/component:component_serializer",
        "@crates_score_tooling//:clap",
        "@crates_score_tooling//:serde_json",
    ],
)

rust_test(
    name = "architecture_adapter_test",
    compile_data = ["score_architecture.sysml"],
    crate = ":architecture_adapter",
)

# Shares the standard-library directory and prepared snapshot.
sysmlv2_library(
    name = "standard_library",
)

sysmlv2_library(
    name = "score_architecture_library",
    include_score_vocabulary = True,
)

# Provides the platform-selected binary for actions and test data.
alias(
    name = "sysmlv2",
    actual = "@sysmlv2_hub//tools/sysmlv2",
)

# Runs the CLI from the directory where bazel run was invoked.
alias(
    name = "sysmlv2_cwd",
    actual = "@sysmlv2_hub//tools/sysmlv2:cwd",
)
