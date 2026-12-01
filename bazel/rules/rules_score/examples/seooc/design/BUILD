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
load(
    "@score_tooling//bazel/rules/rules_score:rules_score.bzl",
    "architectural_design",
)
load("@score_tooling//validation/ai_checker:ai_checker.bzl", "architecture_ai_test")

architectural_design(
    name = "sample_seooc_design",
    dynamic = [
        "dynamic_cast.puml",
        "dynamic_design.puml",
        "dynamic_polling.puml",
        "get_data_async.puml",
        "get_data_async_overview.puml",
        "get_data_cached.puml",
        "get_data_live.puml",
        "get_data_variants.puml",
        "get_number_component.puml",
        "get_number_seooc.puml",
        "get_number_unit.puml",
        "get_number_unit_overview.puml",
        "subdiagrams/get_data.iuml",  # `.iuml`: fragment, `!include`d by scenarios
    ],
    internal_api = [
        "internal_api.puml",
        "internal_api_detail.puml",
    ],
    package = "sample_seooc_api",
    public_api = [
        "public_api.puml",
        "public_api.rst",
    ],
    static = [
        "static_design.puml",
        "overview_design.puml",
        "sub_component_design.puml",
        "index.md",
    ],
    visibility = ["//visibility:public"],
)

# Background context (read-only) for the AI architecture review.
filegroup(
    name = "design_context",
    srcs = ["design_context.md"],
)

architecture_ai_test(
    name = "sample_seooc_design_ai_test",
    context = ":design_context",
    designs = [":sample_seooc_design"],
    tags = ["manual"],
)
