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
load("@flatbuffers//:build_defs.bzl", "flatbuffer_library_public")
load("@rules_rust//rust:defs.bzl", "rust_library")

package(default_visibility = ["//visibility:public"])

exports_files([
    "call_label.fbs",
    "type_description.fbs",
])

flatbuffer_library_public(
    name = "type_fbs_codegen",
    srcs = ["type_description.fbs"],
    outs = ["type_description_generated.rs"],
    language_flag = "--rust",
)

rust_library(
    name = "type_fbs",
    srcs = [":type_fbs_codegen"],
    rustc_flags = ["--cap-lints=allow"],
    deps = ["@crates_score_tooling//:flatbuffers"],
)

flatbuffer_library_public(
    name = "call_fbs_codegen",
    srcs = ["call_label.fbs"],
    outs = ["call_label_generated.rs"],
    includes = ["type_description.fbs"],
    language_flag = "--rust",
)

rust_library(
    name = "call_fbs",
    srcs = [
        "call_lib.rs",
        ":call_fbs_codegen",
    ],
    crate_root = "call_lib.rs",
    rustc_flags = ["--cap-lints=allow"],
    deps = [
        ":type_fbs",
        "@crates_score_tooling//:flatbuffers",
    ],
)

rust_library(
    name = "type_codec",
    srcs = [
        "type_lib.rs",
        "type_serializer.rs",
    ],
    crate_name = "type_codec",
    crate_root = "type_lib.rs",
    edition = "2021",
    deps = [
        ":type_fbs",
        "//tools/metamodel/common:common_types",
        "@crates_score_tooling//:flatbuffers",
    ],
)
