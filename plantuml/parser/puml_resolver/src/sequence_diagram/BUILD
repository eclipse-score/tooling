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
    name = "puml_resolver_sequence",
    srcs = [
        "src/error.rs",
        "src/lib.rs",
        "src/lifecycle_validator.rs",
        "src/participant_table.rs",
        "src/participant_uid.rs",
        "src/sequence_resolver.rs",
        "src/sequence_tree_builder.rs",
        "src/statement_resolver.rs",
    ],
    crate_name = "sequence_resolver",
    crate_root = "src/lib.rs",
    visibility = ["//plantuml/parser:__subpackages__"],
    deps = [
        "//plantuml/parser/puml_parser:parser_core",
        "//plantuml/parser/puml_parser:sequence_diagram",
        "//plantuml/parser/puml_resolver:resolver_traits",
        "//plantuml/parser/puml_resolver:uid_normalization",
        "//plantuml/parser/puml_utils",
        "//tools/metamodel/common:diagnostics",
        "//tools/metamodel/sequence:sequence_diagram",
        "@crates_score_tooling//:log",
        "@crates_score_tooling//:serde",
        "@crates_score_tooling//:serde_json",
        "@crates_score_tooling//:thiserror",
    ],
)

rust_test(
    name = "puml_resolver_sequence_unit_test",
    crate = ":puml_resolver_sequence",
)

rust_test(
    name = "sequence_resolver_it",
    srcs = ["tests/sequence_resolver_test.rs"],
    crate_root = "tests/sequence_resolver_test.rs",
    data = [
        "//plantuml/parser/integration_test/sequence_diagram:sequence_diagram_files",
    ],
    visibility = ["//plantuml/parser:__subpackages__"],
    deps = [
        ":puml_resolver_sequence",
        "//plantuml/parser/integration_test:test_framework",
        "//plantuml/parser/puml_parser:parser_core",
        "//plantuml/parser/puml_parser:sequence_diagram",
        "//plantuml/parser/puml_resolver:resolver_traits",
        "//plantuml/parser/puml_utils",
        "//tools/metamodel/sequence:sequence_diagram",
        "@crates_score_tooling//:serde",
        "@crates_score_tooling//:serde_json",
    ],
)
