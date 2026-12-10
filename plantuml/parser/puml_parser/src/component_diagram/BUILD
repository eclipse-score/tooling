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

filegroup(
    name = "puml_parser_component_files",
    srcs = [
        "src/component_ast.rs",
        "src/component_parser.rs",
        "src/lib.rs",
    ],
    visibility = ["//plantuml/parser:__subpackages__"],
)

rust_library(
    name = "puml_parser_component",
    srcs = [":puml_parser_component_files"],
    compile_data = [
        "//plantuml/parser/puml_parser/src/grammar:component_grammar",
    ],
    crate_name = "component_parser",
    crate_root = "src/lib.rs",
    proc_macro_deps = [
        "@crates_score_tooling//:pest_derive",
    ],
    visibility = ["//plantuml/parser:__subpackages__"],
    deps = [
        "//plantuml/parser/puml_parser:parser_core",
        "//plantuml/parser/puml_utils",
        "//tools/metamodel/common:diagnostics",
        "//tools/metamodel/common:source_location",
        "@crates_score_tooling//:log",
        "@crates_score_tooling//:pest",
        "@crates_score_tooling//:serde",
        "@crates_score_tooling//:thiserror",
    ],
)

rust_test(
    name = "component_unit_test",
    crate = ":puml_parser_component",
    proc_macro_deps = [
        "@crates_score_tooling//:pest_derive",
    ],
)

rust_test(
    name = "component_integration_test",
    srcs = ["test/component_integration_test.rs"],
    args = [
        "--nocapture",
    ],
    data = ["//plantuml/parser/integration_test/component_diagram:component_integration_test_files"],
    proc_macro_deps = [
    ],
    deps = [
        ":puml_parser_component",
        "//plantuml/parser/integration_test:test_framework",
        "//plantuml/parser/puml_parser:parser_core",
        "//plantuml/parser/puml_utils",
    ],
)
