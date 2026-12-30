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

rust_library(
    name = "common_types",
    srcs = ["type_expr.rs"],
    crate_name = "common_types",
    crate_root = "type_expr.rs",
    edition = "2021",
    deps = ["@crates_score_tooling//:serde"],
)

rust_library(
    name = "call_label",
    srcs = ["call_label.rs"],
    crate_name = "call_label",
    crate_root = "call_label.rs",
    edition = "2021",
    deps = [
        ":common_types",
        "@crates_score_tooling//:serde",
    ],
)

rust_test(
    name = "call_label_test",
    crate = ":call_label",
)

rust_library(
    name = "source_location",
    srcs = ["source_location.rs"],
    crate_name = "source_location",
    crate_root = "source_location.rs",
    edition = "2021",
    deps = [
        "@crates_score_tooling//:serde",
    ],
)

rust_library(
    name = "uid_utils",
    srcs = ["uid_utils.rs"],
    crate_name = "uid_utils",
    crate_root = "uid_utils.rs",
    edition = "2021",
)

rust_test(
    name = "uid_utils_unit_test",
    crate = ":uid_utils",
)

rust_test(
    name = "source_location_unit_test",
    crate = ":source_location",
)

rust_library(
    name = "diagnostics",
    srcs = ["diagnostics.rs"],
    crate_name = "diagnostics",
    crate_root = "diagnostics.rs",
    edition = "2021",
    deps = [":source_location"],
)

rust_test(
    name = "diagnostics_unit_test",
    crate = ":diagnostics",
)

rust_library(
    name = "diagnostics_cli",
    srcs = [
        "diagnostics_cli.rs",
        "sarif.rs",
    ],
    crate_name = "diagnostics_cli",
    crate_root = "diagnostics_cli.rs",
    edition = "2021",
    deps = [
        ":diagnostics",
        "@crates_score_tooling//:clap",
        "@crates_score_tooling//:env_logger",
        "@crates_score_tooling//:log",
        "@crates_score_tooling//:serde",
        "@crates_score_tooling//:serde_json",
    ],
)

rust_test(
    name = "diagnostics_cli_unit_test",
    crate = ":diagnostics_cli",
)
