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

load("@rules_python//python:defs.bzl", "py_test")
load(
    "@score_tooling//bazel/rules/rules_score:rules_score.bzl",
    "assumed_system_requirements_spn",
    "component",
    "component_requirements_spn",
    "dependable_element",
    "feature_requirements_spn",
)
load("//lib:artifacts.bzl", "output_file")

# TL3: LOBSTER items converted from needs.json and their traces in the dependable element report.
assumed_system_requirements_spn(
    name = "asr_spn",
    needs = ["//lib:fixtures/needs.json"],
)

feature_requirements_spn(
    name = "feat_req_spn",
    feat_id = "feat__bits",
    needs = ["//lib:fixtures/needs.json"],
)

component_requirements_spn(
    name = "comp_req_spn",
    comp_id = "comp__bits",
    needs = ["//lib:fixtures/needs.json"],
)

component_requirements_spn(
    name = "image_comp_req_spn",
    comp_id = "comp__bits",
    image_srcs = ["diagrams/arch.svg"],
    needs = ["image_needs.json"],
)

component(
    name = "bits_component",
    requirements = [
        ":comp_req_spn",
        ":image_comp_req_spn",
        ":feat_req_spn",
        ":asr_spn",
    ],
    # No units or tests, so the component's LOBSTER CI check fails by design.
    tags = ["manual"],
)

# Development: the element has no units, tests or dependability analysis.
dependable_element(
    name = "bits_lib",
    architectural_design = [],
    components = [":bits_component"],
    dependability_analysis = [],
    integrity_level = "B",
    maturity = "development",
    requirements = [
        ":asr_spn",
        ":feat_req_spn",
    ],
    tags = ["manual"],
    tests = [],
)

output_file(
    name = "bits_lib_report",
    src = ":bits_lib_index",
    output_group = "score_index",
    suffix = "bits_lib_index_report.json",
)

py_test(
    name = "requirements_spn_output_test",
    size = "small",
    srcs = ["requirements_spn_output_test.py"],
    data = [
        ":asr_spn",
        ":bits_lib_doc",
        ":bits_lib_report",
        ":comp_req_spn",
        ":feat_req_spn",
    ],
    env = {
        "LOBSTER_FILES": "$(rootpaths :asr_spn) $(rootpaths :feat_req_spn) $(rootpaths :comp_req_spn)",
        "DE_REPORT": "$(rootpath :bits_lib_report)",
        "SPN_HTML_SITE": "$(rootpath :bits_lib_doc)",
    },
    deps = ["@lobster//lobster/common"],
)
