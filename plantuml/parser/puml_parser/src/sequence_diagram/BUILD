# *******************************************************************************
# Copyright (c) 2025 Contributors to the Eclipse Foundation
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
    name = "puml_parser_sequence",
    srcs = glob(
        ["src/*.rs"],
        exclude = ["src/*_main.rs"],
    ),
    compile_data = [
        "//plantuml/parser/puml_parser/src/grammar:sequence_grammar",
    ],
    crate_name = "sequence_parser",
    proc_macro_deps = [
        "@crates_score_tooling//:pest_derive",
    ],
    visibility = ["//visibility:public"],
    deps = [
        "//plantuml/parser/puml_parser:parser_core",
        "//plantuml/parser/puml_utils",
        "//tools/metamodel/common:diagnostics",
        "//tools/metamodel/common:source_location",
        "@crates_score_tooling//:log",
        "@crates_score_tooling//:pest",
        "@crates_score_tooling//:serde",
        "@crates_score_tooling//:serde_json",
        "@crates_score_tooling//:thiserror",
    ],
)

rust_test(
    name = "sequence_unit_test",
    crate = ":puml_parser_sequence",
    proc_macro_deps = [
        "@crates_score_tooling//:pest_derive",
    ],
)

rust_test(
    name = "sequence_integration_test",
    srcs = ["test/sequence_integration_test.rs"],
    args = [
        "--nocapture",
    ],
    data = ["//plantuml/parser/puml_parser/tests/sequence_diagram:sequence_diagram_files"],
    deps = [
        ":puml_parser_sequence",
        "//plantuml/parser/integration_test:test_framework",
        "//plantuml/parser/puml_parser:parser_core",
        "//plantuml/parser/puml_utils",
    ],
)
