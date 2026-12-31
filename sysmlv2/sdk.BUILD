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

load("@rules_rust//cargo:defs.bzl", "cargo_build_script")
load("@rules_rust//rust:defs.bzl", "rust_library")

package(default_visibility = ["//visibility:public"])

rust_library(
    name = "syntax",
    srcs = glob(["crates/sysmlv2-syntax/src/**/*.rs"]),
    crate_features = ["serde"],
    crate_name = "sysmlv2_syntax",
    crate_root = "crates/sysmlv2-syntax/src/lib.rs",
    edition = "2021",
    version = "0.13.1",
    deps = ["@crates_score_tooling//:serde"],
)

cargo_build_script(
    name = "model_build",
    srcs = ["crates/sysmlv2-model/build.rs"],
    # The fingerprint script reads both crates relative to the model manifest.
    build_script_env = {
        "CARGO_MANIFEST_DIR": "external/{}/crates/sysmlv2-model".format(repository_name()[1:]),
    },
    crate_root = "crates/sysmlv2-model/build.rs",
    data = glob([
        "crates/sysmlv2-model/src/**/*.rs",
        "crates/sysmlv2-syntax/src/**/*.rs",
    ]),
    edition = "2021",
    version = "0.13.1",
)

rust_library(
    name = "model",
    srcs = glob(["crates/sysmlv2-model/src/**/*.rs"]),
    compile_data = glob(["local-packages/*.sysml"]),
    crate_name = "sysmlv2_model",
    crate_root = "crates/sysmlv2-model/src/lib.rs",
    edition = "2021",
    version = "0.13.1",
    deps = [
        ":model_build",
        ":syntax",
        "@crates_score_tooling//:memmap2",
        "@crates_score_tooling//:num-bigint",
        "@crates_score_tooling//:num-integer",
        "@crates_score_tooling//:num-rational",
        "@crates_score_tooling//:num-traits",
        "@crates_score_tooling//:serde",
        "@crates_score_tooling//:serde_json",
        "@crates_score_tooling//:sha1_smol",
        "@crates_score_tooling//:uuid",
    ],
)

rust_library(
    name = "cbor",
    srcs = glob(["crates/sysmlv2-cbor/src/**/*.rs"]),
    crate_name = "sysmlv2_cbor",
    crate_root = "crates/sysmlv2-cbor/src/lib.rs",
    edition = "2021",
    version = "0.13.1",
    deps = [
        ":model",
        "@crates_score_tooling//:serde_json",
        "@crates_score_tooling//:uuid",
    ],
)

rust_library(
    name = "transform",
    srcs = glob(["crates/sysmlv2-transform/src/**/*.rs"]),
    crate_name = "sysmlv2_transform",
    crate_root = "crates/sysmlv2-transform/src/lib.rs",
    edition = "2021",
    version = "0.13.1",
    deps = [
        ":cbor",
        ":model",
        ":syntax",
        "@crates_score_tooling//:serde_json",
        "@crates_score_tooling//:uuid",
    ],
)
