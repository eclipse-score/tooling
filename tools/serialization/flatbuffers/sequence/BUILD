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
load("@rules_rust//rust:defs.bzl", "rust_library", "rust_test")

package(default_visibility = ["//visibility:public"])

flatbuffer_library_public(
    name = "sequence_fbs_codegen",
    srcs = ["sequence_diagram.fbs"],
    outs = ["sequence_diagram_generated.rs"],
    flatc_args = [],
    includes = [
        "//tools/serialization/flatbuffers/common:call_label.fbs",
        "//tools/serialization/flatbuffers/common:type_description.fbs",
    ],
    language_flag = "--rust",
)

rust_library(
    name = "sequence_fbs",
    srcs = [
        "lib.rs",
        ":sequence_fbs_codegen",
    ],
    crate_root = "lib.rs",
    # Generated code from flatc - suppress all lints we can't fix
    rustc_flags = ["--cap-lints=allow"],
    deps = [
        "//tools/serialization/flatbuffers/common:call_fbs",
        "//tools/serialization/flatbuffers/common:type_fbs",
        "@crates_score_tooling//:flatbuffers",
    ],
)

rust_library(
    name = "sequence_serializer",
    srcs = ["sequence_serializer.rs"],
    crate_name = "sequence_serializer",
    crate_root = "sequence_serializer.rs",
    edition = "2021",
    deps = [
        ":sequence_fbs",
        "//tools/metamodel/common:call_label",
        "//tools/metamodel/common:common_types",
        "//tools/metamodel/sequence:sequence_diagram",
        "//tools/serialization/flatbuffers/common:type_codec",
        "@crates_score_tooling//:flatbuffers",
    ],
)

rust_test(
    name = "sequence_serializer_test",
    crate = ":sequence_serializer",
)
