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
load("@rules_rust//rust:defs.bzl", "rust_binary", "rust_library", "rust_test")

exports_files(
    [
        "README.md",
    ],
    visibility = ["//visibility:public"],
)

_SPECIFICATIONS = [
    "docs/specifications/bazel_component.md",
    "docs/specifications/class_design_implementation.md",
    "docs/specifications/class_design_sequence.md",
    "docs/specifications/component_internal_api.md",
    "docs/specifications/component_model.md",
    "docs/specifications/component_public_api.md",
    "docs/specifications/component_sequence.md",
    "docs/specifications/sequence_design.md",
    "docs/specifications/sequence_internal_api.md",
    "docs/specifications/sequence_public_api.md",
    "docs/specifications/sequence_refinement.md",
]

filegroup(
    name = "specifications",
    srcs = _SPECIFICATIONS,
    visibility = ["//visibility:public"],
)

# sequence_design.md has no "Failure Cases" section, which the findings index requires.
filegroup(
    name = "validator_finding_specifications",
    srcs = [spec for spec in _SPECIFICATIONS if spec != "docs/specifications/sequence_design.md"],
    visibility = [
        "//bazel/rules/rules_score:__pkg__",
        "//bazel/rules/rules_score/src/tests:__pkg__",
    ],
)

filegroup(
    name = "validator_finding_sources",
    srcs = glob(
        ["src/**/*.rs"],
        exclude = ["src/**/test/**"],
    ),
    visibility = ["//bazel/rules/rules_score/src/tests:__pkg__"],
)

rust_library(
    name = "validation",
    srcs = [
        "src/lib.rs",
        "src/links/facts.rs",
        "src/links/mod.rs",
        "src/links/refinement_links.rs",
        "src/links/schema.rs",
        "src/links/static_links.rs",
        "src/links/test/facts_test.rs",
        "src/links/test/refinement_links_test.rs",
        "src/links/test/static_links_test.rs",
        "src/models/architecture_tree.rs",
        "src/models/bazel_models.rs",
        "src/models/callback_models.rs",
        "src/models/class_diagram_models.rs",
        "src/models/component_diagram_models.rs",
        "src/models/component_diagram_models/component_diagram_merge.rs",
        "src/models/mod.rs",
        "src/models/sequence_diagram_models.rs",
        "src/models/sequence_flow.rs",
        "src/models/sequence_refinement_models/arguments.rs",
        "src/models/sequence_refinement_models/flatten.rs",
        "src/models/sequence_refinement_models/mod.rs",
        "src/models/sequence_refinement_models/refs.rs",
        "src/models/sequence_refinement_models/window.rs",
        "src/models/shared.rs",
        "src/models/type_names.rs",
        "src/profiles/architectural_design.rs",
        "src/profiles/dependable_element.rs",
        "src/profiles/mod.rs",
        "src/profiles/profile.rs",
        "src/profiles/unit.rs",
        "src/readers/bazel_reader.rs",
        "src/readers/class_diagram_reader.rs",
        "src/readers/component_diagram_reader.rs",
        "src/readers/mod.rs",
        "src/readers/sequence_diagram_reader.rs",
        "src/results/diagnostic_log.rs",
        "src/results/error_models.rs",
        "src/results/mod.rs",
        "src/validators/bazel_component_validator.rs",
        "src/validators/class_design_implementation_validator.rs",
        "src/validators/class_design_sequence_validator.rs",
        "src/validators/component_anchoring_validator.rs",
        "src/validators/component_internal_api_validator.rs",
        "src/validators/component_public_api_validator.rs",
        "src/validators/component_sequence_validator.rs",
        "src/validators/mod.rs",
        "src/validators/public_api_callback_validator.rs",
        "src/validators/sequence_internal_api_validator.rs",
        "src/validators/sequence_public_api_boundary_validator.rs",
        "src/validators/sequence_refinement_validator.rs",
        "src/validators/shared/bipartite_matching.rs",
        "src/validators/shared/callback_bindings.rs",
        "src/validators/shared/diagram_analysis.rs",
        "src/validators/shared/helpers.rs",
        "src/validators/shared/mod.rs",
        "src/validators/shared/type_matching.rs",
        "src/validators/test/class_design_implementation_validator_test.rs",
        "src/validators/test/class_design_sequence_validator_test.rs",
        "src/validators/test/component_internal_api_validator_test.rs",
        "src/validators/test/component_public_api_validator_test.rs",
        "src/validators/test/component_sequence_validator_test.rs",
        "src/validators/test/fixtures.rs",
        "src/validators/test/public_api_callback_validator_test.rs",
        "src/validators/test/sequence_internal_api_validator_test.rs",
        "src/validators/test/sequence_public_api_boundary_validator_test.rs",
        "src/validators/test/sequence_refinement_validator_test.rs",
    ],
    crate_root = "src/lib.rs",
    visibility = ["//visibility:public"],
    deps = [
        "//tools/metamodel/class:class_diagram",
        "//tools/metamodel/common:call_label",
        "//tools/metamodel/common:diagnostics",
        "//tools/metamodel/common:source_location",
        "//tools/metamodel/common:uid_utils",
        "//tools/metamodel/component:component_diagram",
        "//tools/metamodel/sequence:sequence_diagram",
        "//tools/serialization/flatbuffers/class:class_fbs",
        "//tools/serialization/flatbuffers/component:component_fbs",
        "//tools/serialization/flatbuffers/sequence:sequence_fbs",
        "@crates_score_tooling//:clap",
        "@crates_score_tooling//:flatbuffers",
        "@crates_score_tooling//:log",
        "@crates_score_tooling//:pest",
        "@crates_score_tooling//:serde",
        "@crates_score_tooling//:serde_json",
        "@crates_score_tooling//:strsim",
    ],
)

rust_binary(
    name = "validation_cli",
    srcs = [
        "src/main.rs",
        "src/report.rs",
    ],
    crate_root = "src/main.rs",
    visibility = ["//visibility:public"],
    deps = [
        ":validation",
        "//tools/metamodel/common:diagnostics",
        "//tools/metamodel/common:diagnostics_cli",
        "@crates_score_tooling//:clap",
        "@crates_score_tooling//:log",
        "@crates_score_tooling//:serde",
        "@crates_score_tooling//:serde_json",
    ],
)

rust_test(
    name = "validation_test",
    crate = ":validation",
    deps = [
        "//plantuml/parser/puml_parser/src/parser_core:puml_parser_core",
        "//tools/serialization/flatbuffers/sequence:sequence_serializer",
    ],
)

rust_test(
    name = "validation_cli_test",
    crate = ":validation_cli",
)
