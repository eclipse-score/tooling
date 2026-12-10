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
    name = "puml_resolver",
    srcs = ["src/lib.rs"],
    visibility = ["//plantuml/parser:__subpackages__"],
    deps = [
        ":activity_resolver",
        ":class_resolver",
        ":component_resolver",
        ":group_resolution",
        ":resolver_traits",
        ":sequence_resolver",
    ],
)

alias(
    name = "activity_resolver",
    actual = "//plantuml/parser/puml_resolver/src/activity_diagram:puml_resolver_activity",
    visibility = ["//plantuml/parser:__subpackages__"],
)

alias(
    name = "component_resolver",
    actual = "//plantuml/parser/puml_resolver/src/component_diagram:puml_resolver_component",
    visibility = ["//plantuml/parser:__subpackages__"],
)

alias(
    name = "class_resolver",
    actual = "//plantuml/parser/puml_resolver/src/class_diagram:puml_resolver_class",
    visibility = ["//plantuml/parser:__subpackages__"],
)

alias(
    name = "sequence_resolver",
    actual = "//plantuml/parser/puml_resolver/src/sequence_diagram:puml_resolver_sequence",
    visibility = ["//plantuml/parser:__subpackages__"],
)

rust_library(
    name = "resolver_traits",
    srcs = [
        "src/resolver_traits.rs",
    ],
    crate_name = "resolver_traits",
    crate_root = "src/resolver_traits.rs",
    visibility = ["//plantuml/parser:__subpackages__"],
    deps = [
        "//tools/metamodel/common:diagnostics",
        "@crates_score_tooling//:log",
    ],
)

rust_library(
    name = "uid_normalization",
    srcs = [
        "src/uid_normalization.rs",
    ],
    crate_name = "uid_normalization",
    crate_root = "src/uid_normalization.rs",
    visibility = ["//plantuml/parser:__subpackages__"],
    deps = [
        "//plantuml/parser/puml_utils",
        "//tools/metamodel/common:uid_utils",
    ],
)

rust_test(
    name = "uid_normalization_unit_test",
    crate = ":uid_normalization",
)

rust_library(
    name = "group_resolution",
    srcs = [
        "src/group_resolution.rs",
    ],
    crate_name = "group_resolution",
    crate_root = "src/group_resolution.rs",
    visibility = ["//plantuml/parser:__subpackages__"],
    deps = [
        ":uid_normalization",
        "//tools/metamodel/common:source_location",
        "@crates_score_tooling//:thiserror",
    ],
)

rust_test(
    name = "group_resolution_unit_test",
    crate = ":group_resolution",
)
