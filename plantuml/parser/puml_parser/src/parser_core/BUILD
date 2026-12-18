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
    name = "puml_parser_core",
    srcs = [
        "src/call_label_parser.rs",
        "src/common_ast.rs",
        "src/common_parser.rs",
        "src/error.rs",
        "src/lib.rs",
        "src/note_utils.rs",
        "src/type_parser.rs",
    ],
    compile_data = [
        "//plantuml/parser/puml_parser/src/grammar:grammar_files",
    ],
    crate_name = "parser_core",
    crate_root = "src/lib.rs",
    proc_macro_deps = [
        "@crates_score_tooling//:pest_derive",
    ],
    visibility = [
        "//plantuml/parser:__subpackages__",
        "//validation/core:__pkg__",
    ],
    deps = [
        "//plantuml/parser/puml_utils",
        "//tools/metamodel/class:class_diagram",
        "//tools/metamodel/common:diagnostics",
        "//tools/metamodel/common:source_location",
        "//tools/metamodel/sequence:sequence_diagram",
        "@crates_score_tooling//:log",
        "@crates_score_tooling//:pest",
        "@crates_score_tooling//:serde",
        "@crates_score_tooling//:thiserror",
    ],
)

rust_test(
    name = "common_grammar_test",
    crate = ":puml_parser_core",
)
