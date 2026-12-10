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

package(default_visibility = ["//visibility:public"])

# Sequence Diagram Metamodel Library (shared types for PlantUML sequence logic)
rust_library(
    name = "sequence_diagram",
    srcs = ["sequence_logic.rs"],
    crate_name = "sequence_logic",
    crate_root = "sequence_logic.rs",
    edition = "2021",
    deps = [
        "//tools/metamodel/common:call_label",
        "//tools/metamodel/common:source_location",
        "@crates_score_tooling//:serde",
    ],
)

rust_test(
    name = "sequence_diagram_test",
    crate = ":sequence_diagram",
)
